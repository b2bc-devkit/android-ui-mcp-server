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
    clippy::ignored_unit_patterns,
)]

use crate::adb::AdbManager;
use crate::scrcpy::protocol::{
    self, encode_back_or_screen_on, encode_inject_touch_event,
    ACTION_DOWN, ACTION_MOVE, ACTION_UP, POINTER_ID_GENERIC_FINGER,
};
use crate::scrcpy::server_binary::{
    read_server_binary, SCRCPY_SERVER_CLASS_NAME, SCRCPY_SERVER_REMOTE_PATH,
    SCRCPY_SERVER_VERSION,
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

/// A single active scrcpy session for one device serial.
pub struct ScrcpySession {
    pub serial: String,
    pub video_width: u32,
    pub video_height: u32,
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
    pub async fn start(manager: &AdbManager, serial: &str) -> Result<Self, String> {
        // 1. Push scrcpy server jar.
        let jar_bytes = read_server_binary()?;
        let local_jar = std::env::temp_dir().join(format!(
            "scrcpy-server-v{SCRCPY_SERVER_VERSION}-{}.jar",
            uuid::Uuid::new_v4()
        ));
        std::fs::write(&local_jar, &jar_bytes)
            .map_err(|e| format!("Failed to write temp jar: {e}"))?;
        let push = manager.push(
            Some(serial),
            &local_jar.to_string_lossy(),
            SCRCPY_SERVER_REMOTE_PATH,
        );
        // Clean up the temp JAR regardless of push result — it's no longer needed.
        let _ = std::fs::remove_file(&local_jar);
        if !push.success {
            return Err(format!(
                "Failed to push scrcpy server: {}",
                push.error.unwrap_or_else(|| "Unknown adb error".to_string())
            ));
        }

        // 2. Query screen size.
        let result = manager.shell(Some(serial), "wm size");
        let (width, height) = result.output.as_ref().map_or((1080, 1920), |output| {
            parse_screen_size(output).unwrap_or((1080, 1920))
        });

        // 3. Allocate a free local port by binding a listener (kept open for accept).
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .map_err(|e| format!("Failed to bind listener: {e}"))?;
        let local_port = listener
            .local_addr()
            .map_err(|e| e.to_string())?
            .port();

        // 4. Set up ADB reverse tunnel: device `localabstract:scrcpy` → host `tcp:{port}`.
        // When the scrcpy server on the device connects to `localabstract:scrcpy`,
        // ADB forwards the connection to our listener on the host.
        let reverse = manager.reverse_port(
            Some(serial),
            "localabstract:scrcpy",
            &format!("tcp:{local_port}"),
        );
        if !reverse.success {
            return Err(format!(
                "ADB reverse tunnel failed: {}",
                reverse.error.unwrap_or_else(|| "Unknown adb error".to_string())
            ));
        }

        // 5. Launch the scrcpy server on the device.
        // Command: app_process / com.genymobile.scrcpy.Server <version> log_level=info \
        //   video=true audio=false control=true video_codec=h264 max_size=1024 \
        //   send_dummy_byte=true clipboard_autosync=false
        let server_cmd = format!(
            "CLASSPATH={SCRCPY_SERVER_REMOTE_PATH} app_process / {SCRCPY_SERVER_CLASS_NAME} \
             {SCRCPY_SERVER_VERSION} log_level=info \
             video=true audio=false control=true video_codec=h264 max_size=1024 \
             send_dummy_byte=true clipboard_autosync=false"
        );
        // Run in background — the server stays alive and connects to the socket.
        let _ = manager.shell(Some(serial), &format!("{server_cmd} &"));

        // 6. Accept the video socket (first connection from the scrcpy server).
        // Give the server a moment to start and connect.
        log::info!("Waiting for scrcpy video socket on port {local_port}...");
        let video_stream = match tokio::time::timeout(
            std::time::Duration::from_secs(10),
            listener.accept(),
        )
        .await
        {
            Ok(Ok((stream, _))) => stream,
            Ok(Err(e)) => return Err(format!("Failed to accept video socket: {e}")),
            Err(_) => {
                let _ = manager.shell(
                    Some(serial),
                    &format!("reverse --remove localabstract:scrcpy"),
                );
                return Err("Timeout waiting for scrcpy video socket (10s)".to_string());
            }
        };

        // 7. Accept the control socket (second connection).
        let control_stream: Option<TcpStream> = match tokio::time::timeout(
            std::time::Duration::from_secs(5),
            listener.accept(),
        )
        .await
        {
            Ok(Ok((stream, _))) => Some(stream),
            Ok(Err(e)) => {
                log::warn!("Failed to accept control socket: {e} — continuing without control");
                None
            }
            Err(_) => {
                log::warn!("Timeout waiting for scrcpy control socket — continuing without control");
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
        tokio::spawn(async move {
            read_video_stream(video_stream, video_tx_clone, cancel_clone, serial_clone).await;
        });

        log::info!("Scrcpy session started for {serial} ({width}x{height}) on port {local_port}");

        Ok(Self {
            serial: serial.to_string(),
            video_width: width,
            video_height: height,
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
    pub async fn inject_touch(&self, input: LivePreviewTouchInput) -> Result<(), String> {
        let action = input.action.to_scrcpy_action();
        let pointer_x = (input.x.clamp(0.0, 1.0) * self.video_width as f32) as u32;
        let pointer_y = (input.y.clamp(0.0, 1.0) * self.video_height as f32) as u32;
        let pressure: u16 = match input.action {
            TouchAction::Down | TouchAction::Move => 0xFFFF,
            TouchAction::Up | TouchAction::Cancel => 0,
        };
        let msg = encode_inject_touch_event(
            action,
            POINTER_ID_GENERIC_FINGER,
            pointer_x,
            pointer_y,
            self.video_width,
            self.video_height,
            pressure,
            1, // actionButton = primary
            if pressure > 0 { 1 } else { 0 }, // buttons = primary if pressed
        );
        self.send_control(&msg).await
    }

    /// Send a "back" key press to the device (ACTION_DOWN + ACTION_UP).
    pub async fn inject_back(&self) -> Result<(), String> {
        self.send_control(&encode_back_or_screen_on(ACTION_DOWN))
            .await?;
        self.send_control(&encode_back_or_screen_on(ACTION_UP))
            .await
    }

    /// Send raw control bytes over the control socket.
    async fn send_control(&self, msg: &[u8]) -> Result<(), String> {
        let mut guard = self.control.lock().await;
        if let Some(stream) = guard.as_mut() {
            stream.write_all(msg).await.map_err(|e| {
                format!("Control socket write error: {e}")
            })?;
            stream.flush().await.map_err(|e| {
                format!("Control socket flush error: {e}")
            })?;
            Ok(())
        } else {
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
            let _ = m.shell(
                Some(&self.serial),
                "reverse --remove localabstract:scrcpy",
            );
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
    let mut buf = vec![0u8; 65536];

    // Consume the scrcpy 3.x video stream header: 1 dummy byte + 64 bytes
    // device metadata. Without this, the first 65 bytes would be treated as
    // H.264 data and corrupt the decoder.
    let mut header = [0u8; 65];
    if let Err(e) = stream.read_exact(&mut header).await {
        log::warn!("Scrcpy video header read failed for {serial}: {e}");
        return;
    }
    let device_name = String::from_utf8_lossy(&header[1..])
        .trim_end_matches('\0')
        .to_string();
    log::info!("Scrcpy video stream started for {serial} (device: {device_name})");

    loop {
        tokio::select! {
            _ = cancel.cancelled() => break,
            result = stream.read(&mut buf) => {
                match result {
                    Ok(0) => {
                        log::info!("Scrcpy video stream ended for {serial}");
                        break;
                    }
                    Ok(n) => {
                        let packet = ScrcpyVideoPacket {
                            data: buf[..n].to_vec(),
                        };
                        // broadcast::send fails if there are no subscribers —
                        // that's fine, we just drop the packet.
                        let _ = video_tx.send(packet);
                    }
                    Err(e) => {
                        log::warn!("Scrcpy video read error for {serial}: {e}");
                        break;
                    }
                }
            }
        }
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
        Self {
            sessions: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub async fn start(&self, serial: &str) -> Result<(), String> {
        let manager = AdbManager::new()?;
        let session = ScrcpySession::start(&manager, serial).await?;
        self.sessions
            .lock()
            .await
            .insert(serial.to_string(), Arc::new(session));
        Ok(())
    }

    pub async fn stop(&self, serial: &str) -> Result<(), String> {
        let session = self.sessions.lock().await.remove(serial);
        if let Some(session) = session {
            session.stop().await?;
        }
        Ok(())
    }

    pub async fn get(&self, serial: &str) -> Option<Arc<ScrcpySession>> {
        self.sessions.lock().await.get(serial).cloned()
    }

    pub async fn inject_touch(
        &self,
        serial: &str,
        input: LivePreviewTouchInput,
    ) -> Result<(), String> {
        let session = {
            let sessions = self.sessions.lock().await;
            sessions.get(serial).cloned()
        };
        if let Some(session) = session {
            session.inject_touch(input).await
        } else {
            Err(format!("No active scrcpy session for {serial}"))
        }
    }

    pub async fn inject_back(&self, serial: &str) -> Result<(), String> {
        let session = {
            let sessions = self.sessions.lock().await;
            sessions.get(serial).cloned()
        };
        if let Some(session) = session {
            session.inject_back().await
        } else {
            Err(format!("No active scrcpy session for {serial}"))
        }
    }
}
