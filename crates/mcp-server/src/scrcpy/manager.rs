//! Scrcpy session manager — per-device Live Preview sessions.
//!
//! Replaces `src/scrcpy/scrcpyManager.ts`. Pushes the scrcpy server jar to the
//! device via ADB, starts it with `app_process`, sets up an ADB reverse tunnel,
//! and connects to the video + control sockets. Video packets (raw H.264 Annex B)
//! are forwarded to subscribers (typically the WebSocket live-preview endpoint).
//! Touch/back input is serialized and sent over the control socket.
//!
//! Reference implementations:
//! - `scrcpy-mask` (github.com/AkiChase/scrcpy-mask, ~1000★) — Rust scrcpy client
//! - `src/scrcpy/scrcpyManager.ts` — the original TS implementation
//! - `doc/develop.md` in Genymobile/scrcpy — official protocol docs

#![allow(
    clippy::significant_drop_tightening,
    clippy::manual_let_else,
    clippy::missing_const_for_fn,
    clippy::useless_format,
    clippy::too_many_arguments,
    clippy::bool_to_int_with_if,
    clippy::ignored_unit_patterns
)]

use crate::adb::AdbManager;
use crate::scrcpy::protocol::{
    self, encode_back_or_screen_on, encode_inject_keycode, encode_inject_touch_event,
    encode_rotate_device, encode_set_screen_power_mode, ACTION_DOWN, ACTION_MOVE, ACTION_UP,
    KEYCODE_APP_SWITCH, KEYCODE_HOME, KEYCODE_POWER, KEYCODE_SYSRQ, KEYCODE_VOLUME_DOWN,
    KEYCODE_VOLUME_UP, POINTER_ID_GENERIC_FINGER, SCREEN_POWER_MODE_OFF, SCREEN_POWER_MODE_ON,
};
use crate::scrcpy::server_binary::{
    read_server_binary, SCRCPY_SERVER_CLASS_NAME, SCRCPY_SERVER_REMOTE_PATH, SCRCPY_SERVER_VERSION,
};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::io::AsyncWriteExt;
use tokio::net::TcpStream;
use tokio::sync::{broadcast, Mutex};

/// A single normalized (0..1) touch/pointer event from the Live Preview UI.
#[derive(Clone, Debug)]
pub struct LivePreviewTouchInput {
    pub action: TouchAction,
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Debug)]
pub enum TouchAction {
    Down,
    Move,
    Up,
    Cancel,
}

impl TouchAction {
    fn to_scrcpy_action(&self) -> u8 {
        match self {
            Self::Down => ACTION_DOWN,
            Self::Move => ACTION_MOVE,
            Self::Up => ACTION_UP,
            Self::Cancel => protocol::ACTION_CANCEL,
        }
    }
}

/// A video packet broadcast to subscribers (WebSocket live-preview, etc.).
#[derive(Clone, Debug)]
pub struct ScrcpyVideoPacket {
    pub data: Vec<u8>,
}

/// Maximum video dimension — must match the `max_size` parameter in the
/// scrcpy server launch command. The server scales the video so the larger
/// dimension is at most this value, then rounds to a multiple of 8.
/// 768 (down from 1024) reduces the H.264 encoder workload on the device,
/// lowering CPU usage and end-to-end latency while still being readable.
const SCRCPY_MAX_SIZE: u32 = 768;

/// Maximum frame rate — must match the `max_fps` parameter in the scrcpy
/// server launch command. Limiting the frame rate reduces the H.264 encoder
/// load on the device, which lowers end-to-end latency and makes toolbar
/// actions (home, volume, rotate, etc.) feel more responsive in the preview.
/// 30 fps is a good balance between smoothness and latency.
const SCRCPY_MAX_FPS: u32 = 30;

/// A single active scrcpy session for one device serial.
pub struct ScrcpySession {
    pub serial: String,
    /// Physical device screen size (from `wm size`).
    pub video_width: u32,
    pub video_height: u32,
    /// Scaled video size — the actual dimensions of the H.264 stream after
    /// the scrcpy server applies `max_size` scaling and `round8()` rounding.
    /// Touch injection coordinates and the Position screenSize field MUST
    /// use these dimensions, not the physical screen size, because the
    /// scrcpy server's PositionMapper silently drops events whose screenSize
    /// doesn't match the actual video size.
    scaled_width: u32,
    scaled_height: u32,
    /// Broadcast channel for video packets — subscribers receive raw H.264 bytes.
    video_tx: broadcast::Sender<ScrcpyVideoPacket>,
    /// Control socket writer (guarded by a mutex — one control message at a time).
    control: Arc<Mutex<Option<TcpStream>>>,
    /// Cancellation token — stops the video reader task on drop.
    cancel: tokio_util::sync::CancellationToken,
}

impl ScrcpySession {
    /// Start the scrcpy server on the device and begin streaming video.
    ///
    /// Steps:
    /// 1. Push scrcpy-server.jar to the device.
    /// 2. Allocate a free local port for the ADB reverse tunnel.
    /// 3. Set up `adb reverse tcp:{port} localabstract:scrcpy`.
    /// 4. Launch the scrcpy server via `adb shell CLASSPATH=... app_process ...`.
    /// 5. Connect to the video socket (first connection) and control socket.
    /// 6. Spawn a task to read video packets and broadcast them.
    pub async fn start(_manager: &AdbManager, serial: &str) -> Result<Self, String> {
        log::info!("[SCRCPY] [{serial}] starting session");

        // All ADB operations (push, shell, reverse) use the `adb_client` crate
        // which performs blocking TCP I/O. Calling them directly from an async
        // function would block the tokio worker thread, starving the runtime
        // (including the log forwarding task, which is why no [SCRCPY] logs
        // appeared in the frontend). We wrap every blocking ADB call in
        // `spawn_blocking` so it runs on a dedicated blocking thread.

        // 1. Push scrcpy server jar (blocking).
        log::info!("[SCRCPY] [{serial}] loading embedded scrcpy-server v{SCRCPY_SERVER_VERSION}");
        let serial_owned = serial.to_string();
        let push_result: Result<(), String> =
            tokio::task::spawn_blocking(move || -> Result<(), String> {
                let jar_bytes = read_server_binary()?;
                let local_jar = std::env::temp_dir().join(format!(
                    "scrcpy-server-v{SCRCPY_SERVER_VERSION}-{}.jar",
                    uuid::Uuid::new_v4()
                ));
                std::fs::write(&local_jar, &jar_bytes)
                    .map_err(|e| format!("Failed to write temp jar: {e}"))?;
                let manager = AdbManager::new()?;
                let push = manager.push(
                    Some(&serial_owned),
                    &local_jar.to_string_lossy(),
                    SCRCPY_SERVER_REMOTE_PATH,
                );
                // Clean up the temp JAR regardless of push result.
                let _ = std::fs::remove_file(&local_jar);
                if !push.success {
                    return Err(format!(
                        "Failed to push scrcpy server: {}",
                        push.error
                            .unwrap_or_else(|| "Unknown adb error".to_string())
                    ));
                }
                Ok(())
            })
            .await
            .map_err(|e| format!("spawn_blocking join error: {e}"))?;
        push_result?;
        log::info!("[SCRCPY] [{serial}] server JAR pushed to {SCRCPY_SERVER_REMOTE_PATH}");

        // 2. Query screen size (blocking).
        log::info!("[SCRCPY] [{serial}] querying device screen size");
        let serial_owned = serial.to_string();
        let (width, height): (u32, u32) = tokio::task::spawn_blocking(move || -> (u32, u32) {
            let Ok(manager) = AdbManager::new() else {
                return (1080, 1920);
            };
            let result = manager.shell(Some(&serial_owned), "wm size");
            result.output.as_ref().map_or((1080, 1920), |output| {
                parse_screen_size(output).unwrap_or((1080, 1920))
            })
        })
        .await
        .map_err(|e| format!("spawn_blocking join error: {e}"))?;

        // 3. Allocate a free local port by binding a listener (kept open for accept).
        log::info!("[SCRCPY] [{serial}] allocating local video/control listener");
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .map_err(|e| format!("Failed to bind listener: {e}"))?;
        let local_port = listener.local_addr().map_err(|e| e.to_string())?.port();

        // 4. Set up ADB reverse tunnel (blocking).
        // Device `localabstract:scrcpy` → host `tcp:{port}`. When the scrcpy
        // server on the device connects to `localabstract:scrcpy`, ADB forwards
        // the connection to our listener on the host.
        log::info!("[SCRCPY] [{serial}] configuring ADB reverse tunnel on tcp:{local_port}");
        let serial_owned = serial.to_string();
        let reverse_result: Result<(), String> =
            tokio::task::spawn_blocking(move || -> Result<(), String> {
                let manager = AdbManager::new()?;
                let reverse = manager.reverse_port(
                    Some(&serial_owned),
                    "localabstract:scrcpy",
                    &format!("tcp:{local_port}"),
                );
                if !reverse.success {
                    return Err(format!(
                        "ADB reverse tunnel failed: {}",
                        reverse
                            .error
                            .unwrap_or_else(|| "Unknown adb error".to_string())
                    ));
                }
                Ok(())
            })
            .await
            .map_err(|e| format!("spawn_blocking join error: {e}"))?;
        reverse_result?;

        // 5. Launch the scrcpy server on the device (blocking, but quick).
        log::info!("[SCRCPY] [{serial}] launching scrcpy server process");
        // `raw_stream=true` disables all scrcpy framing metadata (sendDeviceMeta,
        // sendFrameMeta, sendDummyByte, sendCodecMeta). This makes the video socket
        // carry pure H.264 Annex B bytes — exactly what extract_and_broadcast_nals
        // expects. Without this, per-frame 12-byte PTS headers and a 12-byte codec
        // header would corrupt the NAL unit parsing.
        //
        // Note: send_dummy_byte is a no-op with adb reverse (tunnelForward=false);
        // the dummy byte is only sent when tunnel_forward=true. raw_stream=true
        // also sets sendDummyByte=false explicitly.
        //
        // CRITICAL: We must redirect stdout/stderr to /dev/null and use `setsid`
        // to fully detach the scrcpy process from the adb shell's stdout pipe.
        // The `adb_client` crate's `shell_command` reads stdout until EOF. If the
        // backgrounded scrcpy server inherits the pipe (which it does with a bare
        // `&`), the pipe never closes and `shell_command` never returns —
        // blocking the spawn_blocking thread forever and preventing the video
        // socket accept from ever running.
        let server_cmd = format!(
            "CLASSPATH={SCRCPY_SERVER_REMOTE_PATH} app_process / {SCRCPY_SERVER_CLASS_NAME} \
             {SCRCPY_SERVER_VERSION} log_level=info \
             video=true audio=false control=true video_codec=h264 max_size={SCRCPY_MAX_SIZE} \
             max_fps={SCRCPY_MAX_FPS} \
             raw_stream=true clipboard_autosync=false"
        );
        // setsid creates a new session (detaches from controlling terminal),
        // </dev/null closes stdin, >/dev/null 2>&1 redirects stdout+stderr to
        // /dev/null, and & backgrounds it. This ensures the adb shell's stdout
        // pipe closes immediately after the shell returns.
        let cmd = format!("setsid sh -c '{server_cmd}' </dev/null >/dev/null 2>&1 &");
        log::debug!("[SCRCPY] [{serial}] shell command: {cmd}");
        let launch_serial = serial.to_string();
        let launch_result = tokio::task::spawn_blocking(move || -> Result<String, String> {
            log::debug!("[SCRCPY] [{launch_serial}] spawn_blocking: creating AdbManager");
            let manager = AdbManager::new().map_err(|e| {
                log::error!("[SCRCPY] [{launch_serial}] AdbManager::new failed: {e}");
                format!("AdbManager::new: {e}")
            })?;
            log::debug!("[SCRCPY] [{launch_serial}] spawn_blocking: sending shell command");
            let result = manager.shell(Some(&launch_serial), &cmd);
            log::debug!(
                "[SCRCPY] [{launch_serial}] spawn_blocking: shell returned success={} output={:?} error={:?}",
                result.success,
                result.output,
                result.error
            );
            if result.success {
                Ok(result.output.unwrap_or_default())
            } else {
                Err(result.error.unwrap_or_else(|| "Unknown adb error".to_string()))
            }
        })
        .await
        .map_err(|e| format!("spawn_blocking join error: {e}"))?;
        if let Err(e) = &launch_result {
            log::warn!("[SCRCPY] [{serial}] server launch shell returned error: {e}");
        } else {
            log::info!("[SCRCPY] [{serial}] server launch shell returned successfully");
        }

        // 6. Accept the video socket (first connection from the scrcpy server).
        // Give the server a moment to start and connect.
        log::info!(
            "[SCRCPY] [{serial}] waiting for video socket on port {local_port} (10s timeout)..."
        );
        let video_stream = match tokio::time::timeout(
            std::time::Duration::from_secs(10),
            listener.accept(),
        )
        .await
        {
            Ok(Ok((stream, addr))) => {
                log::info!("[SCRCPY] [{serial}] video socket accepted from {addr}");
                stream
            }
            Ok(Err(e)) => {
                log::error!("[SCRCPY] [{serial}] failed to accept video socket: {e}");
                return Err(format!("Failed to accept video socket: {e}"));
            }
            Err(_) => {
                log::error!("[SCRCPY] [{serial}] TIMEOUT waiting for video socket (10s) — server may not have started");
                // Clean up the reverse tunnel (blocking).
                let serial_owned = serial.to_string();
                let _ = tokio::task::spawn_blocking(move || {
                    if let Ok(manager) = AdbManager::new() {
                        let _ = manager
                            .shell(Some(&serial_owned), "reverse --remove localabstract:scrcpy");
                    }
                })
                .await;
                return Err("Timeout waiting for scrcpy video socket (10s)".to_string());
            }
        };

        log::info!(
            "[SCRCPY] [{serial}] video socket connected, waiting for control socket (5s)..."
        );
        // 7. Accept the control socket (second connection).
        let control_stream: Option<TcpStream> = match tokio::time::timeout(
            std::time::Duration::from_secs(5),
            listener.accept(),
        )
        .await
        {
            Ok(Ok((stream, addr))) => {
                log::info!("[SCRCPY] [{serial}] control socket accepted from {addr}");
                Some(stream)
            }
            Ok(Err(e)) => {
                log::warn!("[SCRCPY] [{serial}] failed to accept control socket: {e} — continuing without control");
                None
            }
            Err(_) => {
                log::warn!(
                    "[SCRCPY] [{serial}] timeout waiting for control socket — continuing without control"
                );
                None
            }
        };

        // 8. Set up broadcast channel for video packets.
        let (video_tx, _) = broadcast::channel::<ScrcpyVideoPacket>(64);

        // 9. Spawn the video reader task.
        let cancel = tokio_util::sync::CancellationToken::new();
        let cancel_clone = cancel.clone();
        let video_tx_clone = video_tx.clone();
        let serial_clone = serial.to_string();
        log::info!("[SCRCPY] [{serial}] spawning video reader task");
        tokio::spawn(async move {
            read_video_stream(video_stream, video_tx_clone, cancel_clone, serial_clone).await;
        });

        log::info!("[SCRCPY] [{serial}] session fully started: {width}x{height} on port {local_port}, control={}", control_stream.is_some());

        let (scaled_width, scaled_height) =
            compute_scaled_video_size(width, height, SCRCPY_MAX_SIZE);
        log::info!(
            "[SCRCPY] [{serial}] scaled video size: {width}x{height} → {scaled_width}x{scaled_height} (max_size={SCRCPY_MAX_SIZE})"
        );

        Ok(Self {
            serial: serial.to_string(),
            video_width: width,
            video_height: height,
            scaled_width,
            scaled_height,
            video_tx,
            control: Arc::new(Mutex::new(control_stream)),
            cancel,
        })
    }

    /// Subscribe to the video packet stream.
    /// Each subscriber receives raw H.264 Annex B bytes as they arrive.
    pub fn subscribe_video(&self) -> broadcast::Receiver<ScrcpyVideoPacket> {
        self.video_tx.subscribe()
    }

    /// Send a normalized touch/pointer event to the device via the control socket.
    ///
    /// Coordinates are scaled to the **scaled video size** (not the physical
    /// screen size), because the scrcpy server's PositionMapper compares the
    /// Position's screenSize against the actual video dimensions and silently
    /// drops events that don't match.
    pub async fn inject_touch(&self, input: LivePreviewTouchInput) -> Result<(), String> {
        let action = input.action.to_scrcpy_action();
        let pointer_x = (input.x.clamp(0.0, 1.0) * self.scaled_width as f32) as u32;
        let pointer_y = (input.y.clamp(0.0, 1.0) * self.scaled_height as f32) as u32;
        let pressure: u16 = match input.action {
            TouchAction::Down | TouchAction::Move => 0xFFFF,
            TouchAction::Up | TouchAction::Cancel => 0,
        };
        let msg = encode_inject_touch_event(
            action,
            POINTER_ID_GENERIC_FINGER,
            pointer_x,
            pointer_y,
            self.scaled_width,
            self.scaled_height,
            pressure,
            1,                                // actionButton = primary
            if pressure > 0 { 1 } else { 0 }, // buttons = primary if pressed
        );
        self.send_control(&msg).await
    }

    /// Send a "back" key press to the device (ACTION_DOWN + ACTION_UP).
    pub async fn inject_back(&self) -> Result<(), String> {
        log::debug!(
            "[SCRCPY] [{}] control: back (KEYCODE_BACK) — sending ACTION_DOWN+UP",
            self.serial
        );
        self.send_control(&encode_back_or_screen_on(ACTION_DOWN))
            .await?;
        self.send_control(&encode_back_or_screen_on(ACTION_UP))
            .await
    }

    /// Send a "home" key press to the device (ACTION_DOWN + ACTION_UP).
    pub async fn inject_home(&self) -> Result<(), String> {
        log::debug!(
            "[SCRCPY] [{}] control: home (KEYCODE_HOME=3) — sending ACTION_DOWN+UP",
            self.serial
        );
        self.inject_keycode_press(KEYCODE_HOME).await
    }

    /// Send a "recent apps" key press to the device (ACTION_DOWN + ACTION_UP).
    pub async fn inject_app_switch(&self) -> Result<(), String> {
        log::debug!(
            "[SCRCPY] [{}] control: recent apps (KEYCODE_APP_SWITCH=187) — sending ACTION_DOWN+UP",
            self.serial
        );
        self.inject_keycode_press(KEYCODE_APP_SWITCH).await
    }

    /// Send a "power" key press to the device (ACTION_DOWN + ACTION_UP).
    /// Toggles the screen on/off.
    pub async fn inject_power(&self) -> Result<(), String> {
        log::debug!(
            "[SCRCPY] [{}] control: power (KEYCODE_POWER=26) — sending ACTION_DOWN+UP (toggles screen)",
            self.serial
        );
        self.inject_keycode_press(KEYCODE_POWER).await
    }

    /// Send a "volume up" key press to the device (ACTION_DOWN + ACTION_UP).
    pub async fn inject_volume_up(&self) -> Result<(), String> {
        log::debug!(
            "[SCRCPY] [{}] control: volume up (KEYCODE_VOLUME_UP=24) — sending ACTION_DOWN+UP",
            self.serial
        );
        self.inject_keycode_press(KEYCODE_VOLUME_UP).await
    }

    /// Send a "volume down" key press to the device (ACTION_DOWN + ACTION_UP).
    pub async fn inject_volume_down(&self) -> Result<(), String> {
        log::debug!(
            "[SCRCPY] [{}] control: volume down (KEYCODE_VOLUME_DOWN=25) — sending ACTION_DOWN+UP",
            self.serial
        );
        self.inject_keycode_press(KEYCODE_VOLUME_DOWN).await
    }

    /// Send a "screenshot" key press to the device (ACTION_DOWN + ACTION_UP).
    /// Triggers Android's built-in screenshot (KEYCODE_SYSRQ = 120).
    pub async fn inject_screenshot(&self) -> Result<(), String> {
        log::debug!(
            "[SCRCPY] [{}] control: screenshot (KEYCODE_SYSRQ=120) — sending ACTION_DOWN+UP",
            self.serial
        );
        self.inject_keycode_press(KEYCODE_SYSRQ).await
    }

    /// Rotate the device screen (toggles between portrait and landscape).
    pub async fn rotate_device(&self) -> Result<(), String> {
        log::debug!(
            "[SCRCPY] [{}] control: rotate device (TYPE_ROTATE_DEVICE=0x0A) — sending toggle",
            self.serial
        );
        self.send_control(&encode_rotate_device()).await
    }

    /// Turn the device screen on.
    pub async fn screen_on(&self) -> Result<(), String> {
        log::debug!(
            "[SCRCPY] [{}] control: screen on (TYPE_SET_SCREEN_POWER_MODE=0x09, mode=ON=1)",
            self.serial
        );
        self.send_control(&encode_set_screen_power_mode(SCREEN_POWER_MODE_ON))
            .await
    }

    /// Turn the device screen off.
    pub async fn screen_off(&self) -> Result<(), String> {
        log::debug!(
            "[SCRCPY] [{}] control: screen off (TYPE_SET_SCREEN_POWER_MODE=0x09, mode=OFF=0)",
            self.serial
        );
        self.send_control(&encode_set_screen_power_mode(SCREEN_POWER_MODE_OFF))
            .await
    }

    /// Send a single keycode as a key press (ACTION_DOWN + ACTION_UP).
    async fn inject_keycode_press(&self, keycode: u32) -> Result<(), String> {
        log::trace!(
            "[SCRCPY] [{}] inject_keycode_press: keycode={} — ACTION_DOWN",
            self.serial,
            keycode
        );
        self.send_control(&encode_inject_keycode(ACTION_DOWN, keycode, 0, 0))
            .await?;
        log::trace!(
            "[SCRCPY] [{}] inject_keycode_press: keycode={} — ACTION_UP",
            self.serial,
            keycode
        );
        self.send_control(&encode_inject_keycode(ACTION_UP, keycode, 0, 0))
            .await
    }

    /// Send raw control bytes over the control socket.
    async fn send_control(&self, msg: &[u8]) -> Result<(), String> {
        let mut guard = self.control.lock().await;
        if let Some(stream) = guard.as_mut() {
            stream.write_all(msg).await.map_err(|e| {
                log::warn!(
                    "[SCRCPY] [{}] control socket write error ({} bytes): {e}",
                    self.serial,
                    msg.len()
                );
                format!("Control socket write error: {e}")
            })?;
            stream.flush().await.map_err(|e| {
                log::warn!(
                    "[SCRCPY] [{}] control socket flush error ({} bytes): {e}",
                    self.serial,
                    msg.len()
                );
                format!("Control socket flush error: {e}")
            })?;
            log::trace!(
                "[SCRCPY] [{}] control: sent {} byte(s) OK (type=0x{:02X})",
                self.serial,
                msg.len(),
                msg[0]
            );
            Ok(())
        } else {
            log::warn!(
                "[SCRCPY] [{}] control: socket is closed — cannot send {} byte(s) (type=0x{:02X})",
                self.serial,
                msg.len(),
                msg[0]
            );
            Err("Control socket is closed".to_string())
        }
    }

    /// Stop the scrcpy server and release all resources.
    pub async fn stop(&self) -> Result<(), String> {
        self.cancel.cancel();
        // Close the control socket.
        {
            let mut guard = self.control.lock().await;
            *guard = None;
        }
        // Kill the scrcpy-server process on the device and remove the ADB reverse tunnel.
        let manager = AdbManager::new();
        if let Ok(m) = manager {
            // Kill the scrcpy server process by its class name to avoid
            // leaving zombie processes on the device.
            let _ = m.shell(
                Some(&self.serial),
                "pkill -f com.genymobile.scrcpy.Server 2>/dev/null; true",
            );
            let _ = m.shell(Some(&self.serial), "reverse --remove localabstract:scrcpy");
        }
        log::info!("Scrcpy session stopped for {}", self.serial);
        Ok(())
    }
}

impl Drop for ScrcpySession {
    fn drop(&mut self) {
        self.cancel.cancel();
    }
}

/// Background task: read raw H.264 bytes from the video socket and broadcast
/// them to subscribers. Runs until the cancellation token is triggered or the
/// socket is closed.
async fn read_video_stream(
    mut stream: TcpStream,
    video_tx: broadcast::Sender<ScrcpyVideoPacket>,
    cancel: tokio_util::sync::CancellationToken,
    serial: String,
) {
    use tokio::io::AsyncReadExt;
    let mut read_buf = vec![0u8; 65536];

    // With raw_stream=true, the scrcpy server sends pure H.264 Annex B bytes
    // — no device meta header, no dummy byte, no codec meta, no per-frame PTS
    // headers. The first bytes are the start of the H.264 stream (typically an
    // SPS NAL unit starting with 00 00 00 01 67...).
    log::info!("[SCRCPY] [{serial}] video reader task started — reading H.264 stream");

    // Accumulate raw H.264 Annex B bytes and extract complete NAL units.
    // The frontend's WebCodecs decoder expects each WebSocket binary message
    // to have a 2-byte header: [kind, keyframe] followed by the NAL unit data.
    //   kind=0 → configuration (SPS/PPS), kind=1 → data (frame)
    //   keyframe=1 → IDR frame, keyframe=0 → delta frame
    //
    // The @yume-chan/scrcpy-decoder-webcodecs library requires:
    //   1. Configuration packets to contain BOTH SPS and PPS NAL units in a
    //      single buffer (Annex B format with start codes). The library's
    //      h264SearchConfiguration scans the buffer for both NAL types and
    //      throws "Invalid data" if either is missing.
    //   2. Data packets to be in Annex B format (with start codes), because
    //      the WebCodecs VideoDecoder is configured without an AVCC
    //      `description` field, so it expects Annex B chunks.
    //   3. The first keyframe after configuration is concatenated with the
    //      raw config data by the decoder — both parts must have start codes
    //      for the combined chunk to be valid Annex B.
    let mut accum: Vec<u8> = Vec::with_capacity(65536);
    let mut read_count: u64 = 0;
    let mut total_bytes: u64 = 0;
    let mut nal_count: u64 = 0;
    // Buffered SPS and PPS NAL units (with start codes). scrcpy sends SPS
    // immediately followed by PPS; we buffer both and emit a single combined
    // configuration packet once both are available.
    let mut sps_buffer: Option<Vec<u8>> = None;
    let mut pps_buffer: Option<Vec<u8>> = None;

    loop {
        tokio::select! {
            _ = cancel.cancelled() => {
                log::info!("[SCRCPY] [{serial}] video reader cancelled (reads={read_count}, bytes={total_bytes}, nals={nal_count})");
                break;
            }
            result = stream.read(&mut read_buf) => {
                match result {
                    Ok(0) => {
                        log::info!("[SCRCPY] [{serial}] video stream ended (EOF) after reads={read_count} bytes={total_bytes} nals={nal_count}");
                        break;
                    }
                    Ok(n) => {
                        read_count += 1;
                        total_bytes += n as u64;
                        if read_count <= 5 || read_count % 100 == 0 {
                            log::debug!(
                                "[SCRCPY] [{serial}] video read #{read_count}: {n} bytes (total={total_bytes}), accum before={}",
                                accum.len()
                            );
                        }
                        accum.extend_from_slice(&read_buf[..n]);
                        // Log first bytes for protocol debugging
                        if read_count == 1 {
                            let preview: Vec<String> = read_buf[..n.min(32)]
                                .iter()
                                .map(|b| format!("{b:02x}"))
                                .collect();
                            log::info!("[SCRCPY] [{serial}] first read bytes: {}", preview.join(" "));
                        }
                        // Extract and broadcast all complete NAL units from the
                        // accumulator. Incomplete trailing bytes are kept for
                        // the next read.
                        let nals_before = nal_count;
                        extract_and_broadcast_nals(
                            &mut accum,
                            &video_tx,
                            &serial,
                            &mut nal_count,
                            &mut sps_buffer,
                            &mut pps_buffer,
                        );
                        let nals_this = nal_count - nals_before;
                        if nals_this > 0 && (nal_count <= 10 || nal_count % 100 == 0) {
                            log::debug!("[SCRCPY] [{serial}] extracted {nals_this} NAL unit(s) (total={nal_count}), accum after={}", accum.len());
                        }
                    }
                    Err(e) => {
                        log::warn!("[SCRCPY] [{serial}] video read error: {e} (after reads={read_count} bytes={total_bytes} nals={nal_count})");
                        break;
                    }
                }
            }
        }
    }
}

/// H.264 NAL unit types.
const NAL_TYPE_SPS: u8 = 7;
const NAL_TYPE_PPS: u8 = 8;
const NAL_TYPE_IDR: u8 = 5;

/// Find the position of the next H.264 Annex B start code in `buf` starting
/// from `from`. Returns the index of the first byte of the start code
/// (either `00 00 00 01` or `00 00 01`).
fn find_start_code(buf: &[u8], from: usize) -> Option<usize> {
    if from + 2 >= buf.len() {
        return None;
    }
    let mut i = from;
    while i + 2 < buf.len() {
        // 3-byte start code: 00 00 01
        if buf[i] == 0 && buf[i + 1] == 0 && buf[i + 2] == 1 {
            return Some(i);
        }
        i += 1;
    }
    None
}

/// Return the length of the start code at position `pos` (4 for `00 00 00 01`,
/// 3 for `00 00 01`).
fn start_code_len(buf: &[u8], pos: usize) -> usize {
    if pos + 3 < buf.len()
        && buf[pos] == 0
        && buf[pos + 1] == 0
        && buf[pos + 2] == 0
        && buf[pos + 3] == 1
    {
        4
    } else {
        3
    }
}

/// Extract complete NAL units from the accumulator buffer and broadcast each
/// one (wrapped with the 2-byte kind/keyframe header) to subscribers.
///
/// NAL units are delimited by Annex B start codes (`00 00 00 01` or
/// `00 00 01`). A complete NAL unit runs from one start code to the next
/// (exclusive of the next start code, but **inclusive** of its own start
/// code). Trailing bytes after the last start code are incomplete and are
/// kept in `accum` for the next read.
///
/// **SPS and PPS handling**: The frontend's WebCodecs decoder
/// (`@yume-chan/scrcpy-decoder-webcodecs`) requires a single configuration
/// packet containing BOTH SPS (NAL type 7) and PPS (NAL type 8) in one
/// buffer. scrcpy sends them as consecutive NAL units, so we buffer each
/// one in `sps_buffer`/`pps_buffer` and emit a combined `kind=0` packet
/// once both are available. The combined data includes start codes so the
/// decoder's `h264SearchConfiguration` can find both NAL types.
///
/// **Data NALs**: All other NAL units (IDR, non-IDR, SEI, etc.) are sent
/// individually as `kind=1` data packets, **with their start code
/// included**. The WebCodecs `VideoDecoder` is configured without an AVCC
/// `description`, so it expects Annex B format chunks (start-code prefixed).
fn extract_and_broadcast_nals(
    accum: &mut Vec<u8>,
    video_tx: &broadcast::Sender<ScrcpyVideoPacket>,
    serial: &str,
    nal_count: &mut u64,
    sps_buffer: &mut Option<Vec<u8>>,
    pps_buffer: &mut Option<Vec<u8>>,
) {
    loop {
        // Find the first start code.
        let first_sc = match find_start_code(accum, 0) {
            Some(pos) => pos,
            None => return, // no start code yet — need more data
        };
        let first_sc_len = start_code_len(accum, first_sc);

        // Find the next start code after the first one — that's the boundary
        // of the first NAL unit.
        let next_sc = find_start_code(accum, first_sc + first_sc_len);

        let (nal_start, nal_end) = match next_sc {
            Some(pos) => (first_sc, pos),
            None => {
                // No next start code — the NAL unit might be complete if the
                // accumulator is large enough (heuristic: wait for more data
                // unless we have a lot). For scrcpy, NAL units are typically
                // small enough to fit in one TCP read, so we return and wait.
                return;
            }
        };

        // Extract the NAL unit data INCLUDING its start code.
        // The WebCodecs decoder expects Annex B format (start-code prefixed).
        let nal_data = &accum[nal_start..nal_end];

        // Determine NAL type from the first byte after the start code.
        let nal_type = nal_data[first_sc_len] & 0x1F;

        *nal_count += 1;
        if *nal_count <= 10 || *nal_count % 100 == 0 {
            let nal_names = ["", "", "", "", "", "IDR", "SEI", "SPS", "PPS"];
            let type_name = nal_names.get(nal_type as usize).copied().unwrap_or("");
            log::debug!(
                "[SCRCPY] [{serial}] NAL #{}: type={nal_type}({type_name}) size={}",
                *nal_count,
                nal_data.len()
            );
        }

        if nal_type == NAL_TYPE_SPS {
            // Buffer SPS (with start code) for combined config packet.
            *sps_buffer = Some(nal_data.to_vec());
            // If PPS was already buffered, emit the combined config packet.
            if let Some(pps) = pps_buffer.take() {
                emit_config_packet(sps_buffer.take(), Some(pps), video_tx, serial);
            }
        } else if nal_type == NAL_TYPE_PPS {
            // Buffer PPS (with start code) for combined config packet.
            *pps_buffer = Some(nal_data.to_vec());
            // If SPS was already buffered, emit the combined config packet.
            if sps_buffer.is_some() {
                emit_config_packet(sps_buffer.take(), pps_buffer.take(), video_tx, serial);
            }
        } else {
            // Data NAL — send with start code included.
            let keyframe: u8 = if nal_type == NAL_TYPE_IDR { 1 } else { 0 };
            let mut packet = Vec::with_capacity(2 + nal_data.len());
            packet.push(1); // kind = data
            packet.push(keyframe);
            packet.extend_from_slice(nal_data);
            let _ = video_tx.send(ScrcpyVideoPacket { data: packet });
        }

        // Remove consumed bytes (up to and including the NAL unit) from the
        // accumulator. The next start code becomes the new beginning.
        accum.drain(0..nal_end);
    }
}

/// Build and send a combined configuration packet (kind=0) containing both
/// SPS and PPS NAL units (with start codes) in a single buffer.
fn emit_config_packet(
    sps: Option<Vec<u8>>,
    pps: Option<Vec<u8>>,
    video_tx: &broadcast::Sender<ScrcpyVideoPacket>,
    serial: &str,
) {
    let (Some(sps), Some(pps)) = (sps, pps) else {
        return;
    };
    let mut config = Vec::with_capacity(sps.len() + pps.len());
    config.extend_from_slice(&sps);
    config.extend_from_slice(&pps);
    log::info!(
        "[SCRCPY] [{serial}] emitting config packet: SPS={}B + PPS={}B = {}B total",
        sps.len(),
        pps.len(),
        config.len()
    );
    let mut packet = Vec::with_capacity(2 + config.len());
    packet.push(0); // kind = configuration
    packet.push(0); // keyframe = 0 (not applicable for config)
    packet.extend_from_slice(&config);
    let _ = video_tx.send(ScrcpyVideoPacket { data: packet });
}

/// Compute the scaled video size by replicating scrcpy's `Size.limit(maxSize)`
/// followed by `Size.round8()`. The scrcpy server scales the video so the
/// larger dimension is at most `max_size`, then rounds dimensions to multiples
/// of 8 (major rounds down, minor rounds to nearest).
///
/// This MUST match the server's calculation exactly, because the
/// `PositionMapper` on the server compares the touch event's `screenSize`
/// against this value and silently drops events that don't match.
fn compute_scaled_video_size(width: u32, height: u32, max_size: u32) -> (u32, u32) {
    // Replicate Size.limit(maxSize)
    let (w, h) = if max_size == 0 {
        (width, height)
    } else {
        let portrait = height > width;
        let major = if portrait { height } else { width };
        if major <= max_size {
            (width, height)
        } else {
            let minor = if portrait { width } else { height };
            let new_major = max_size;
            let new_minor = max_size * minor / major;
            if portrait {
                (new_minor, new_major)
            } else {
                (new_major, new_minor)
            }
        }
    };

    // Replicate Size.round8()
    let portrait = h > w;
    let major = if portrait { h } else { w };
    let minor = if portrait { w } else { h };

    // major &= ~7 (round down to not exceed the initial size)
    let major_rounded = major & !7;
    // minor = (minor + 4) & ~7 (round to nearest to minimize aspect ratio distortion)
    let mut minor_rounded = (minor + 4) & !7;
    if minor_rounded > major_rounded {
        minor_rounded = major_rounded;
    }

    if portrait {
        (minor_rounded, major_rounded)
    } else {
        (major_rounded, minor_rounded)
    }
}

fn parse_screen_size(output: &str) -> Option<(u32, u32)> {
    // Parse "Physical size: 1080x1920"
    for line in output.lines() {
        if line.contains("Physical size:") {
            let parts: Vec<&str> = line.split(':').collect();
            if parts.len() == 2 {
                let dims: Vec<u32> = parts[1]
                    .trim()
                    .split('x')
                    .filter_map(|s| s.trim().parse().ok())
                    .collect();
                if dims.len() == 2 {
                    return Some((dims[0], dims[1]));
                }
            }
        }
    }
    None
}

/// Registry of active Live Preview sessions, keyed by device serial.
pub struct ScrcpySessionManager {
    sessions: Arc<Mutex<HashMap<String, Arc<ScrcpySession>>>>,
}

impl Default for ScrcpySessionManager {
    fn default() -> Self {
        Self::new()
    }
}

impl ScrcpySessionManager {
    pub fn new() -> Self {
        log::trace!("[scrcpy_manager::ScrcpySessionManager::new] entered");
        Self {
            sessions: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub async fn start(&self, serial: &str) -> Result<(), String> {
        log::trace!("[scrcpy_manager::ScrcpySessionManager::start] entered with serial={serial:?}");
        // Check if a session already exists for this serial.
        {
            let sessions = self.sessions.lock().await;
            if let Some(existing) = sessions.get(serial) {
                log::info!(
                    "[scrcpy_manager::ScrcpySessionManager::start] reusing existing session for {serial:?} ({}x{})",
                    existing.video_width,
                    existing.video_height
                );
                return Ok(());
            }
        }
        let manager = AdbManager::new().map_err(|e| {
            log::error!(
                "[scrcpy_manager::ScrcpySessionManager::start] AdbManager::new() failed: {e}"
            );
            e
        })?;
        log::debug!("[scrcpy_manager::ScrcpySessionManager::start] calling ScrcpySession::start for {serial:?}");
        let session = ScrcpySession::start(&manager, serial).await?;
        log::debug!("[scrcpy_manager::ScrcpySessionManager::start] ScrcpySession::start returned Ok for {serial:?}");
        self.sessions
            .lock()
            .await
            .insert(serial.to_string(), Arc::new(session));
        log::info!(
            "[scrcpy_manager::ScrcpySessionManager::start] session registered for {serial:?}"
        );
        Ok(())
    }

    pub async fn stop(&self, serial: &str) -> Result<(), String> {
        log::trace!("[scrcpy_manager::ScrcpySessionManager::stop] entered with serial={serial:?}");
        let session = self.sessions.lock().await.remove(serial);
        if let Some(session) = session {
            session.stop().await?;
        } else {
            log::debug!(
                "[scrcpy_manager::ScrcpySessionManager::stop] no session found for {serial:?}"
            );
        }
        Ok(())
    }

    pub async fn get(&self, serial: &str) -> Option<Arc<ScrcpySession>> {
        log::trace!("[scrcpy_manager::ScrcpySessionManager::get] entered with serial={serial:?}");
        self.sessions.lock().await.get(serial).cloned()
    }

    pub async fn inject_touch(
        &self,
        serial: &str,
        input: LivePreviewTouchInput,
    ) -> Result<(), String> {
        log::trace!(
            "[scrcpy_manager::ScrcpySessionManager::inject_touch] entered with serial={serial:?}"
        );
        let session = {
            let sessions = self.sessions.lock().await;
            sessions.get(serial).cloned()
        };
        if let Some(session) = session {
            session.inject_touch(input).await
        } else {
            log::error!("[scrcpy_manager::ScrcpySessionManager::inject_touch] no active session for {serial:?}");
            Err(format!("No active scrcpy session for {serial}"))
        }
    }

    pub async fn inject_back(&self, serial: &str) -> Result<(), String> {
        log::trace!(
            "[scrcpy_manager::ScrcpySessionManager::inject_back] entered with serial={serial:?}"
        );
        let session = {
            let sessions = self.sessions.lock().await;
            sessions.get(serial).cloned()
        };
        if let Some(session) = session {
            session.inject_back().await
        } else {
            log::error!("[scrcpy_manager::ScrcpySessionManager::inject_back] no active session for {serial:?}");
            Err(format!("No active scrcpy session for {serial}"))
        }
    }

    pub async fn inject_home(&self, serial: &str) -> Result<(), String> {
        log::debug!("[scrcpy_manager] inject_home: serial={serial:?}");
        let session = self.get_session(serial).await?;
        session.inject_home().await
    }

    pub async fn inject_app_switch(&self, serial: &str) -> Result<(), String> {
        log::debug!("[scrcpy_manager] inject_app_switch: serial={serial:?}");
        let session = self.get_session(serial).await?;
        session.inject_app_switch().await
    }

    pub async fn inject_power(&self, serial: &str) -> Result<(), String> {
        log::debug!("[scrcpy_manager] inject_power: serial={serial:?}");
        let session = self.get_session(serial).await?;
        session.inject_power().await
    }

    pub async fn inject_volume_up(&self, serial: &str) -> Result<(), String> {
        log::debug!("[scrcpy_manager] inject_volume_up: serial={serial:?}");
        let session = self.get_session(serial).await?;
        session.inject_volume_up().await
    }

    pub async fn inject_volume_down(&self, serial: &str) -> Result<(), String> {
        log::debug!("[scrcpy_manager] inject_volume_down: serial={serial:?}");
        let session = self.get_session(serial).await?;
        session.inject_volume_down().await
    }

    pub async fn inject_screenshot(&self, serial: &str) -> Result<(), String> {
        log::debug!("[scrcpy_manager] inject_screenshot: serial={serial:?}");
        let session = self.get_session(serial).await?;
        session.inject_screenshot().await
    }

    pub async fn rotate_device(&self, serial: &str) -> Result<(), String> {
        log::debug!("[scrcpy_manager] rotate_device: serial={serial:?}");
        // Use `adb emu rotate` (emulator console command) instead of scrcpy's
        // TYPE_ROTATE_DEVICE, which doesn't work on headless emulators (-no-window)
        // because there's no display surface for WindowManager to rotate.
        let serial = serial.to_string();
        tokio::task::spawn_blocking(move || adb_emu_command(&serial, &["rotate"]))
            .await
            .map_err(|e| format!("spawn_blocking: {e}"))?
    }

    pub async fn screen_on(&self, serial: &str) -> Result<(), String> {
        log::debug!("[scrcpy_manager] screen_on: serial={serial:?}");
        // Use `adb shell input keyevent 224` (KEYCODE_WAKEUP) instead of scrcpy's
        // TYPE_SET_SCREEN_POWER_MODE, which doesn't work on headless emulators.
        let serial = serial.to_string();
        tokio::task::spawn_blocking(move || adb_shell_keyevent(&serial, 224))
            .await
            .map_err(|e| format!("spawn_blocking: {e}"))?
    }

    pub async fn screen_off(&self, serial: &str) -> Result<(), String> {
        log::debug!("[scrcpy_manager] screen_off: serial={serial:?}");
        // Use `adb shell input keyevent 223` (KEYCODE_SLEEP) instead of scrcpy's
        // TYPE_SET_SCREEN_POWER_MODE, which doesn't work on headless emulators.
        let serial = serial.to_string();
        tokio::task::spawn_blocking(move || adb_shell_keyevent(&serial, 223))
            .await
            .map_err(|e| format!("spawn_blocking: {e}"))?
    }

    /// Get a session by serial, or return an error if no active session exists.
    async fn get_session(&self, serial: &str) -> Result<Arc<ScrcpySession>, String> {
        let session = {
            let sessions = self.sessions.lock().await;
            sessions.get(serial).cloned()
        };
        session.ok_or_else(|| {
            log::warn!("[scrcpy_manager] no active scrcpy session for {serial:?}");
            format!("No active scrcpy session for {serial}")
        })
    }

    /// Stop every active session. Called during application shutdown to close
    /// all ADB reverse tunnels and on-device scrcpy server processes. Returns
    /// once all sessions have been stopped (or errored, which is logged).
    pub async fn stop_all(&self) {
        log::trace!("[scrcpy_manager::ScrcpySessionManager::stop_all] entered");
        let sessions: Vec<(String, Arc<ScrcpySession>)> =
            self.sessions.lock().await.drain().collect();
        log::info!(
            "[scrcpy_manager::ScrcpySessionManager::stop_all] stopping {} session(s)",
            sessions.len()
        );
        for (serial, session) in sessions {
            if let Err(error) = session.stop().await {
                log::warn!("[scrcpy_manager::ScrcpySessionManager::stop_all] [{serial}] error during stop: {error}");
            }
        }
    }
}

// --- ADB helper functions for device-level operations ---

/// Run an `adb -s <serial> emu <args>` command (emulator console command).
///
/// `adb emu` is an emulator console command (not a shell command), so it must
/// be invoked directly via the adb binary, not through `adb_client`'s
/// `shell_command`. This mirrors the approach used in `emulator_manager.rs`
/// for `adb emu avd name`.
fn adb_emu_command(serial: &str, args: &[&str]) -> Result<(), String> {
    let adb_path = which::which("adb").map_err(|e| format!("adb not found: {e}"))?;
    let mut full_args = vec!["-s", serial, "emu"];
    full_args.extend_from_slice(args);
    log::debug!("[SCRCPY] adb emu command: adb {}", full_args.join(" "));
    let output = std::process::Command::new(adb_path)
        .args(&full_args)
        .output()
        .map_err(|e| format!("adb emu command failed: {e}"))?;
    if output.status.success() {
        log::debug!(
            "[SCRCPY] adb emu command succeeded: {}",
            String::from_utf8_lossy(&output.stdout).trim()
        );
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        log::warn!("[SCRCPY] adb emu command failed: {stderr}");
        Err(format!("adb emu command failed: {stderr}"))
    }
}

/// Send a keyevent to the device via `adb shell input keyevent <keycode>`.
///
/// Uses ADB shell (not scrcpy control messages) because some scrcpy control
/// messages (TYPE_SET_SCREEN_POWER_MODE, TYPE_ROTATE_DEVICE) don't work on
/// headless emulators (`-no-window`).
fn adb_shell_keyevent(serial: &str, keycode: u32) -> Result<(), String> {
    let manager = AdbManager::new().map_err(|e| format!("AdbManager: {e}"))?;
    let cmd = format!("input keyevent {keycode}");
    log::debug!("[SCRCPY] adb shell keyevent: adb -s {serial} shell {cmd}");
    let result = manager.shell(Some(serial), &cmd);
    if result.success {
        log::debug!("[SCRCPY] adb shell keyevent {keycode} succeeded");
        Ok(())
    } else {
        let err = result
            .error
            .unwrap_or_else(|| "adb shell keyevent failed".to_string());
        log::warn!("[SCRCPY] adb shell keyevent {keycode} failed: {err}");
        Err(err)
    }
}
