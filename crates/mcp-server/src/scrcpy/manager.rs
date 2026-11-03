//! Scrcpy session manager — per-device Live Preview sessions.
//!
//! Replaces `src/scrcpy/scrcpyManager.ts`. Pushes the scrcpy server jar to the
//! device via ADB, starts it with `app_process`, sets up an ADB reverse tunnel,
//! and connects to the video + control sockets. Video packets (H.264 Annex B
//! payloads framed by scrcpy's 12-byte frame-meta headers) are forwarded to
//! subscribers (the native Tauri live-preview channel).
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
    reason = "scrcpy control/input encoding mirrors the upstream protocol helpers; pedantic rewrites would diverge from the reference"
)]

use crate::adb::AdbManager;
use crate::scrcpy::protocol::{
    self, ACTION_DOWN, ACTION_MOVE, ACTION_UP, KEYCODE_APP_SWITCH, KEYCODE_HOME, KEYCODE_POWER,
    KEYCODE_SYSRQ, KEYCODE_VOLUME_DOWN, KEYCODE_VOLUME_UP, POINTER_ID_GENERIC_FINGER,
    SCREEN_POWER_MODE_OFF, SCREEN_POWER_MODE_ON, encode_back_or_screen_on, encode_inject_keycode,
    encode_inject_touch_event, encode_rotate_device, encode_set_screen_power_mode,
};
use crate::scrcpy::server_binary::{
    SCRCPY_SERVER_CLASS_NAME, SCRCPY_SERVER_REMOTE_PATH, SCRCPY_SERVER_VERSION, read_server_binary,
};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::sync::{Mutex, Notify, broadcast};
use tokio_util::sync::CancellationToken;

/// A single normalized (0..1) touch/pointer event from the Live Preview UI.
#[derive(Clone, Debug)]
pub struct LivePreviewTouchInput {
    /// Touch action (down/move/up/cancel).
    pub action: TouchAction,
    /// Normalized X coordinate (0..1).
    pub x: f32,
    /// Normalized Y coordinate (0..1).
    pub y: f32,
}

#[derive(Clone, Debug)]
/// Touch action for scrcpy control events.
pub enum TouchAction {
    /// Finger pressed down.
    Down,
    /// Finger moved while pressed.
    Move,
    /// Finger released.
    Up,
    /// Gesture cancelled.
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
    /// Raw H.264 video packet data.
    pub data: bytes::Bytes,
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

/// Default encoder bit rate (4 Mbps) for 768px @30fps.
const SCRCPY_DEFAULT_BIT_RATE: u64 = 4_000_000;

/// User-tunable stream-quality options for a Live Preview session.
///
/// Mapped onto scrcpy server launch parameters; stored per serial in the
/// manager so session restarts (rotate, options change) keep the values.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScrcpyStreamOptions {
    /// Cap on the video's larger dimension (`max_size`); 0 = original device
    /// size (no scaling, heaviest encoder load).
    pub max_size: u32,
    /// Frame-rate cap (`max_fps`).
    pub max_fps: u32,
    /// Encoder bit rate in bits per second (`video_bit_rate`).
    pub video_bit_rate: u64,
    /// Keep the device screen awake while streaming (`stay_awake`).
    pub stay_awake: bool,
    /// Draw a visual indicator at touch points on the device (`show_touches`).
    pub show_touches: bool,
    /// Mirror the device clipboard to the host (`clipboard_autosync`).
    pub clipboard_autosync: bool,
    /// Share the host's internet/DNS with the emulator. Not a scrcpy launch
    /// parameter — applied to the running emulator (best-effort) and to AVD
    /// launches (`-dns-server`).
    #[serde(default = "default_share_host_internet")]
    pub share_host_internet: bool,
}

fn default_share_host_internet() -> bool {
    true
}

impl Default for ScrcpyStreamOptions {
    fn default() -> Self {
        Self {
            max_size: SCRCPY_MAX_SIZE,
            max_fps: SCRCPY_MAX_FPS,
            video_bit_rate: SCRCPY_DEFAULT_BIT_RATE,
            stay_awake: false,
            show_touches: true,
            clipboard_autosync: false,
            share_host_internet: true,
        }
    }
}

/// Max time to wait for the target device to become usable before giving up
/// on session start: ADB state `device` AND `sys.boot_completed=1`.
/// Starting a preview while an emulator is still booting would otherwise
/// fail the JAR push with `device offline` — and even once ADB reports
/// `device`, `app_process`/`wm` are only usable after boot completes.
const DEVICE_READY_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(120);

/// How long an input command (`inject_touch`, hardware keys) waits for a
/// session whose `start` is still in flight before giving up. Resolves the
/// moment the session registers, so input arriving mid-boot (user tapping
/// the "starting…" preview) is delivered instead of erroring instantly.
const INJECT_SESSION_WAIT: std::time::Duration = std::time::Duration::from_secs(30);

/// Quiet period applied to stream-option updates before a live session is
/// restarted — the settings UI emits several `set_options` calls per slider
/// drag and each restart costs a server spawn, so only the newest update
/// performs the restart.
const SET_OPTIONS_DEBOUNCE: std::time::Duration = std::time::Duration::from_millis(400);
/// Polling interval for the readiness checks in [`wait_for_device_ready`].
const DEVICE_READY_POLL: std::time::Duration = std::time::Duration::from_secs(1);
/// Max time a single readiness probe (device list + `boot_completed` shell)
/// may take before being abandoned. A wedged adbd accepts the connection
/// but never answers, and an uninterruptible `adb_client` call would hang
/// `wait_for_device_ready` past its deadline forever (leaked blocking
/// thread per probe: bounded by DEVICE_READY_TIMEOUT / POLL in the worst
/// case).
const DEVICE_PROBE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);
/// Consecutive adbd-answer timeouts after which the device is declared
/// wedged instead of waiting out the full [`DEVICE_READY_TIMEOUT`]. A hung
/// shell call means adbd accepts the TCP connection but never replies —
/// pathological (normal boot answers `getprop` quickly), unlike `Absent`
/// which is a normal transitional state worth polling for.
const ADB_UNRESPONSIVE_PROBES: u32 = 8;
/// Deadline for the best-effort ADB helpers around a failed session start
/// (post-mortem server-state probe, reverse-tunnel/process cleanup). Their
/// shell calls are uninterruptible once adbd wedges, so the whole blocking
/// block gets one outer timeout — abandoning it leaks one thread but keeps
/// the error path moving.
const SCRCPY_ADB_OP_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);

/// Time to wait for the scrcpy server to connect back over the ADB reverse
/// tunnel. On a freshly booted emulator `app_process` startup can take well
/// over 10 s, so keep this generous — a longer wait only delays the error
/// when the server truly failed to launch.
const VIDEO_SOCKET_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);
/// Time to wait for the control socket once the video socket is connected.
const CONTROL_SOCKET_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);
/// Time to wait for the 12-byte codec-meta header on the video socket.
const CODEC_META_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);

/// Best-effort "share host internet" applied to a running emulator when the
/// preview option is enabled. Production images (`ro.build.type=user`) deny
/// `adb root` and offer no runtime DNS API — the reliable lever is
/// `-dns-server` at AVD launch — so all this can do is disable Private DNS
/// (which would bypass the emulator's resolver anyway) and bounce Wi‑Fi so
/// DHCP re-acquires the emulator's DNS forwarder. Emulators only — a
/// physical device has its own connectivity.
async fn share_host_internet(serial: String) {
    if !serial.starts_with("emulator-") {
        return;
    }
    let _ = tokio::task::spawn_blocking(move || {
        let serial = serial.as_str();
        let Ok(manager) = AdbManager::new() else {
            log::warn!("[SCRCPY] {serial}: share host internet skipped — no ADB manager");
            return;
        };
        log::info!("[SCRCPY] {serial}: applying share host internet (private DNS off)");
        let private_dns = manager.shell(Some(serial), "settings put global private_dns_mode off");
        if !private_dns.success {
            log::warn!(
                "[SCRCPY] {serial}: failed to disable private DNS: {}",
                private_dns.error.as_deref().unwrap_or("unknown error")
            );
        }
        // Bounce Wi‑Fi only when it is currently on — re-enabling a radio the
        // user deliberately switched off would be a surprise.
        let wifi_on = manager
            .shell(Some(serial), "settings get global wifi_on")
            .output
            .as_deref()
            .map(str::trim)
            == Some("1");
        if wifi_on {
            log::debug!("[SCRCPY] {serial}: bouncing Wi-Fi to refresh DHCP/DNS");
            let _ = manager.shell(Some(serial), "svc wifi disable");
            std::thread::sleep(std::time::Duration::from_secs(1));
            let enable = manager.shell(Some(serial), "svc wifi enable");
            if !enable.success {
                log::warn!(
                    "[SCRCPY] {serial}: failed to re-enable Wi-Fi: {}",
                    enable.error.as_deref().unwrap_or("unknown error")
                );
            }
        }
    })
    .await;
}

/// Post-mortem context logged when the scrcpy server never connected back:
/// whether the `app_process` is still alive, the tail of the session's own
/// log file (the server's stderr — where bind/codec/startup failures are
/// reported), and the `scrcpy` logcat tag as a fallback.
async fn log_scrcpy_server_state(serial: &str, log_path: &str) {
    let serial_owned = serial.to_string();
    let log_path_owned = log_path.to_string();
    let serial_timeout = serial_owned.clone();
    let _ = tokio::time::timeout(
        SCRCPY_ADB_OP_TIMEOUT,
        tokio::task::spawn_blocking(move || {
            let serial = serial_owned.as_str();
            let Ok(manager) = AdbManager::new() else {
                return;
            };
            // `pidof` matches the process name only (`comm` = "app_process")
            // and can never see the Java class name; `pgrep -f` matches the
            // full cmdline. The `[S]` bracket keeps the probe's own `sh -c`
            // cmdline — which contains the literal pattern — from matching.
            let pid = manager
                .shell(
                    Some(serial),
                    "pgrep -f 'com.genymobile.scrcpy.[S]erver'",
                )
                .output
                .map(|o| o.trim().to_string())
                .unwrap_or_default();
            if pid.is_empty() {
                log::warn!(
                    "[SCRCPY] {serial}: server process is not running — crashed or never spawned"
                );
            } else {
                log::warn!(
                    "[SCRCPY] {serial}: server alive (pid {pid}) but never connected back — reverse tunnel problem?"
                );
            }
            // The server's stderr was redirected to its own log file — this
            // is where the real crash reason lives (logcat shows nothing for
            // app_process-only failures).
            if let Some(server_log) = manager
                .shell(
                    Some(serial),
                    &format!("tail -n 40 '{log_path_owned}' 2>/dev/null"),
                )
                .output
            {
                for line in server_log
                    .lines()
                    .filter(|l| !l.trim().is_empty())
                    .take(30)
                {
                    log::warn!("[SCRCPY] {serial}: server log: {line}");
                }
            }
            if let Some(logcat) = manager
                .shell(Some(serial), "logcat -d -t 40 -s scrcpy")
                .output
            {
                for line in logcat.lines().filter(|l| !l.trim().is_empty()).take(20) {
                    log::warn!("[SCRCPY] {serial}: {line}");
                }
            }
        }),
    )
    .await
    .inspect_err(|_| {
        log::warn!(
            "[SCRCPY] {serial_timeout}: post-mortem probe timed out — adbd not answering"
        );
    });
}

/// Best-effort teardown after a failed [`ScrcpySession::start`]: kill the
/// on-device scrcpy server process (it may still be starting and would linger
/// as a zombie otherwise) and remove the session's reverse tunnel. All ADB
/// I/O is blocking, so it runs inside `spawn_blocking`.
async fn cleanup_failed_start(serial: &str, socket_name: &str) {
    let serial_owned = serial.to_string();
    let reverse_spec = format!("localabstract:{socket_name}");
    let serial_timeout = serial_owned.clone();
    let _ = tokio::time::timeout(
        SCRCPY_ADB_OP_TIMEOUT,
        tokio::task::spawn_blocking(move || {
            if let Ok(manager) = AdbManager::new() {
                // `[S]` bracket: keeps the pattern from matching the
                // `sh -c` wrapper whose own cmdline contains the literal
                // class name (pkill would SIGTERM its parent shell).
                let _ = manager.shell(
                    Some(&serial_owned),
                    "pkill -f 'com.genymobile.scrcpy.[S]erver' 2>/dev/null; true",
                );
                let _ = manager.reverse_remove(Some(&serial_owned), &reverse_spec);
            }
        }),
    )
    .await
    .inspect_err(|_| {
        log::warn!("[SCRCPY] {serial_timeout}: cleanup timed out — adbd not answering");
    });
}

/// Poll `pgrep -f` until the scrcpy server process disappears, then return.
///
/// An `app_process` that aborts during startup (missing CLASSPATH jar, bad
/// option, encoder init failure) never reaches the video socket, so the
/// caller would otherwise burn the whole accept timeout on a corpse. Gives
/// the process a short grace period first — `pgrep` cannot see it until
/// `app_process` execs and adopts the server class name — and treats ADB
/// errors as "alive" so a flaky shell never fakes a death.
///
/// `pidof` cannot be used here: it matches the kernel `comm` name
/// ("app_process"), not the cmdline, so it would report a healthy server
/// as dead and the cleanup would then SIGTERM it mid-startup.
async fn wait_for_server_death(serial: &str) {
    const GRACE: std::time::Duration = std::time::Duration::from_millis(1500);
    const POLL: std::time::Duration = std::time::Duration::from_millis(700);
    tokio::time::sleep(GRACE).await;
    let serial_owned = serial.to_string();
    loop {
        let serial = serial_owned.clone();
        let alive = tokio::task::spawn_blocking(move || {
            AdbManager::new()
                .ok()
                .and_then(|manager| {
                    manager
                        .shell(Some(&serial), "pgrep -f 'com.genymobile.scrcpy.[S]erver'")
                        .output
                })
                .is_none_or(|output| !output.trim().is_empty())
        })
        .await
        .unwrap_or(true);
        if !alive {
            return;
        }
        tokio::time::sleep(POLL).await;
    }
}

/// Result of a single device-readiness probe inside [`wait_for_device_ready`].
enum DeviceProbe {
    /// Serial absent from `adb devices`, or still in a non-`device` state
    /// (e.g. `offline` while the emulator registers with ADB).
    Absent,
    /// ADB sees the device (`state == "device"`) but Android has not
    /// finished booting (`sys.boot_completed` is still 0).
    Booting,
    /// Device fully usable — safe to push/start the scrcpy server.
    Ready,
}

/// Poll ADB every [`DEVICE_READY_POLL`] until the device is ready (state `device`
/// AND `sys.boot_completed=1`) or [`DEVICE_READY_TIMEOUT`] elapses.
/// `adb_client` does synchronous TCP I/O, so each poll runs inside
/// `spawn_blocking` to keep the tokio worker free.
///
/// `on_phase` is invoked whenever the observed startup phase — or its
/// diagnostic detail — changes so the admin UI can show granular progress
/// ("waiting for device" → "booting", or why the wait is stuck) instead of
/// a bare spinner. It only fires on transitions, not per poll.
/// # Errors
async fn wait_for_device_ready(
    serial: &str,
    on_phase: &mut (dyn FnMut(ScrcpyStartupPhase, Option<String>) + Send),
) -> Result<(), String> {
    let deadline = tokio::time::Instant::now() + DEVICE_READY_TIMEOUT;
    let mut logged_wait = false;
    let mut reported: Option<(ScrcpyStartupPhase, Option<String>)> = None;
    let mut consecutive_timeouts = 0u32;
    loop {
        let serial_owned = serial.to_string();
        let probe = if let Ok(joined) = tokio::time::timeout(
            DEVICE_PROBE_TIMEOUT,
            tokio::task::spawn_blocking(move || -> DeviceProbe {
                let Ok(manager) = AdbManager::new() else {
                    return DeviceProbe::Absent;
                };
                let Ok(devices) = manager.list_devices() else {
                    return DeviceProbe::Absent;
                };
                let Some(device) = devices.iter().find(|d| d.serial == serial_owned) else {
                    return DeviceProbe::Absent;
                };
                if device.state != "device" {
                    return DeviceProbe::Absent;
                }
                let boot = manager.shell(Some(&serial_owned), "getprop sys.boot_completed");
                if boot.success && boot.output.as_deref().map(str::trim) == Some("1") {
                    DeviceProbe::Ready
                } else {
                    DeviceProbe::Booting
                }
            }),
        )
        .await
        {
            consecutive_timeouts = 0;
            joined.map_err(|e| format!("device readiness check failed: {e}"))?
        } else {
            consecutive_timeouts += 1;
            if consecutive_timeouts == 1 || consecutive_timeouts.is_multiple_of(5) {
                log::warn!(
                    "[SCRCPY] [{serial}] readiness probe timed out after {DEVICE_PROBE_TIMEOUT:?} — adbd not answering ({consecutive_timeouts} in a row)"
                );
            }
            if consecutive_timeouts >= ADB_UNRESPONSIVE_PROBES {
                return Err(format!(
                    "device {serial}: adbd not responding — shell calls hang (emulator likely wedged; restart it)"
                ));
            }
            DeviceProbe::Absent
        };
        if matches!(probe, DeviceProbe::Ready) {
            return Ok(());
        }
        let phase = match probe {
            DeviceProbe::Absent => ScrcpyStartupPhase::WaitingForDevice,
            DeviceProbe::Booting => ScrcpyStartupPhase::Booting,
            DeviceProbe::Ready => unreachable!("ready returns above"),
        };
        // A repeatedly hung `getprop` means the device is present but its
        // adbd is wedged — surface that diagnosis in the startup overlay
        // instead of letting it sit on a bare "waiting for device" spinner.
        let detail = (consecutive_timeouts >= 3).then(|| {
            format!(
                "adbd is not answering ({consecutive_timeouts} timeouts) — the device may be wedged"
            )
        });
        let state = (phase, detail);
        if reported.as_ref() != Some(&state) {
            on_phase(phase, state.1.clone());
            reported = Some(state);
        }
        if tokio::time::Instant::now() >= deadline {
            return Err(format!(
                "device {serial} did not become ready within {}s",
                DEVICE_READY_TIMEOUT.as_secs()
            ));
        }
        if !logged_wait {
            log::debug!("[SCRCPY] [{serial}] device not ready yet — waiting");
            logged_wait = true;
        }
        tokio::time::sleep(DEVICE_READY_POLL).await;
    }
}

/// Whether the bundled scrcpy-server JAR must be pushed to the device
/// before the server can launch.
#[derive(Clone, Copy, Debug)]
pub enum ServerJar {
    /// The JAR is absent (or unknown) on the device — push it first.
    Push,
    /// A previous session already pushed it — the file in `/data/local/tmp`
    /// persists for the device's lifetime, so the push can be skipped.
    Reuse,
}

/// A single active scrcpy session for one device serial.
#[derive(Debug)]
pub struct ScrcpySession {
    /// Device serial number.
    pub serial: String,
    /// Per-session local-abstract socket name (`scrcpy_{hex}`) — `stop`
    /// removes exactly this reverse tunnel, not a shared `scrcpy` one.
    socket_name: String,
    /// Device-side path of this session's server stdout/stderr log.
    server_log_path: String,
    /// Physical device screen width (from `wm size`); swapped on rotation.
    pub video_width: AtomicU32,
    /// Physical device screen height (from `wm size`); swapped on rotation.
    pub video_height: AtomicU32,
    /// Scaled video width — the H.264 stream width after scrcpy `max_size` scaling.
    scaled_width: AtomicU32,
    /// Scaled video height — the H.264 stream height after scrcpy `max_size` scaling.
    scaled_height: AtomicU32,
    /// Broadcast sender for video packets — subscribers receive raw H.264 bytes.
    video_tx: broadcast::Sender<ScrcpyVideoPacket>,
    /// Buffered receiver created at session start — first subscriber drains it.
    initial_video_rx: parking_lot::Mutex<Option<broadcast::Receiver<ScrcpyVideoPacket>>>,
    /// Most recent codec-config packet (SPS/PPS) seen by the reader.
    last_config: Arc<parking_lot::Mutex<Option<ScrcpyVideoPacket>>>,
    /// Control socket writer — one control message at a time, guarded by a mutex.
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
    /// 3. Set up `adb reverse tcp:{port} localabstract:scrcpy_{scid}`.
    /// 4. Launch the scrcpy server via `adb shell CLASSPATH=... app_process ...`.
    /// 5. Connect to the video socket (first connection) and control socket.
    /// 6. Spawn a task to read video packets and broadcast them.
    /// # Errors
    pub async fn start(
        _manager: &AdbManager,
        serial: &str,
        options: &ScrcpyStreamOptions,
        on_phase: &mut (dyn FnMut(ScrcpyStartupPhase, Option<String>) + Send),
        jar: ServerJar,
    ) -> Result<Self, String> {
        log::info!("[SCRCPY] [{serial}] starting session (options={options:?})");

        // A preview requested while the emulator is still booting: wait for
        // the device to be fully usable instead of failing the JAR push with
        // `device offline`.
        wait_for_device_ready(serial, on_phase).await?;
        on_phase(ScrcpyStartupPhase::Starting, None);

        // All ADB operations (push, shell, reverse) use the `adb_client` crate
        // which performs blocking TCP I/O. Calling them directly from an async
        // function would block the tokio worker thread, starving the runtime
        // (including the log forwarding task, which is why no [SCRCPY] logs
        // appeared in the frontend). We wrap every blocking ADB call in
        // `spawn_blocking` so it runs on a dedicated blocking thread.

        // 1. Push scrcpy server jar (blocking) — skipped on restarts: the
        // JAR persists in /data/local/tmp for the device's lifetime.
        if matches!(jar, ServerJar::Reuse) {
            log::info!(
                "[SCRCPY] [{serial}] reusing scrcpy-server v{SCRCPY_SERVER_VERSION} already on device"
            );
        } else {
            log::info!(
                "[SCRCPY] [{serial}] loading embedded scrcpy-server v{SCRCPY_SERVER_VERSION}"
            );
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
        }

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

        // A non-negative scid makes the server bind `localabstract:scrcpy_{hex}`
        // instead of the shared `localabstract:scrcpy`. Every session gets its
        // own socket name — a still-dying server from a previous session can't
        // make the new one crash with "address already in use".
        let scid = u32::try_from(uuid::Uuid::new_v4().as_u128() & 0x7fff_ffff).unwrap_or_default();
        let socket_name = format!("scrcpy_{scid:08x}");
        let server_log_path = format!("/data/local/tmp/{socket_name}.log");

        // 3. Allocate a free local port by binding a listener (kept open for accept).
        log::info!("[SCRCPY] [{serial}] allocating local video/control listener");
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .map_err(|e| format!("Failed to bind listener: {e}"))?;
        let local_port = listener.local_addr().map_err(|e| e.to_string())?.port();

        // 4. Set up ADB reverse tunnel (blocking).
        // Device `localabstract:{socket_name}` → host `tcp:{port}`. When the
        // scrcpy server on the device connects to its socket, ADB forwards
        // the connection to our listener on the host.
        let reverse_spec = format!("localabstract:{socket_name}");
        log::info!(
            "[SCRCPY] [{serial}] configuring ADB reverse tunnel {reverse_spec} → tcp:{local_port}"
        );
        let serial_owned = serial.to_string();
        let reverse_result: Result<(), String> =
            tokio::task::spawn_blocking(move || -> Result<(), String> {
                let manager = AdbManager::new()?;
                let reverse = manager.reverse_port(
                    Some(&serial_owned),
                    &reverse_spec,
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
        // Framing options (scrcpy v3.1, Options.java):
        //   send_device_meta=false → no device-name preamble on the video socket
        //   send_frame_meta=true   → each packet prefixed with a 12-byte header
        //     (u64 pts_and_flags BE — PACKET_FLAG_CONFIG = 1<<63 marks the codec
        //     config packet, PACKET_FLAG_KEY_FRAME = 1<<62 marks keyframes —
        //     plus u32 packet size BE). This lets the reader consume a whole
        //     packet per iteration instead of scanning for the *next* Annex B
        //     start code, which delayed every frame by one frame.
        //   send_codec_meta=true   → a 12-byte header (u32 codec id + u32 width
        //     + u32 height, all BE) is written once before the stream; we read
        //     it to learn the authoritative scaled video size.
        //   send_dummy_byte=false  → no-op over adb reverse anyway.
        //   video_bit_rate=4000000 → 4 Mbps for 768px @30fps (lower bitrate =
        //     less encode/decode latency).
        //
        // CRITICAL: We must redirect stdout/stderr to /dev/null and use `setsid`
        // to fully detach the scrcpy process from the adb shell's stdout pipe.
        // The `adb_client` crate's `shell_command` reads stdout until EOF. If the
        // backgrounded scrcpy server inherits the pipe (which it does with a bare
        // `&`), the pipe never closes and `shell_command` never returns —
        // blocking the spawn_blocking thread forever and preventing the video
        // socket accept from ever running.
        // scid is parsed by the server as a *hexadecimal* string
        // (`Integer.parseInt(value, 16)` in Options.parse) — pass %08x, the
        // same format that yields the socket name `scrcpy_{scid:08x}`.
        let server_cmd = format!(
            "CLASSPATH={SCRCPY_SERVER_REMOTE_PATH} app_process / {SCRCPY_SERVER_CLASS_NAME} \
             {SCRCPY_SERVER_VERSION} log_level=info scid={scid:08x} \
             video=true audio=false control=true video_codec=h264 max_size={} \
             max_fps={} video_bit_rate={} stay_awake={} show_touches={} \
             send_device_meta=false send_frame_meta=true send_codec_meta=true \
             send_dummy_byte=false clipboard_autosync={} cleanup=false power_on=true",
            options.max_size,
            options.max_fps,
            options.video_bit_rate,
            options.stay_awake,
            options.show_touches,
            options.clipboard_autosync,
        );
        // setsid creates a new session (detaches from controlling terminal),
        // </dev/null closes stdin, and & backgrounds the server. stdout+stderr
        // go to a per-session log file instead of /dev/null so a crashed
        // server's error (bind failure, encoder init, bad option) survives
        // for the post-mortem probe — and the file is not the adb shell's
        // stdout pipe, so `shell` still returns immediately.
        let cmd = format!("setsid sh -c '{server_cmd}' </dev/null >'{server_log_path}' 2>&1 &");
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
            "[SCRCPY] [{serial}] waiting for video socket on port {local_port} ({}s timeout)...",
            VIDEO_SOCKET_TIMEOUT.as_secs()
        );
        // Race the socket accept against a server-death watcher: a server
        // that aborts during startup is reported in ~2s instead of after the
        // full socket timeout.
        let video_stream = {
            let death = wait_for_server_death(serial);
            tokio::pin!(death);
            let accept_or_death = async {
                tokio::select! {
                    accept = listener.accept() => Ok(accept),
                    () = &mut death => Err(()),
                }
            };
            match tokio::time::timeout(VIDEO_SOCKET_TIMEOUT, accept_or_death).await {
                Ok(Ok(Ok((stream, addr)))) => {
                    log::info!("[SCRCPY] [{serial}] video socket accepted from {addr}");
                    stream
                }
                Ok(Ok(Err(e))) => {
                    log::error!("[SCRCPY] [{serial}] failed to accept video socket: {e}");
                    cleanup_failed_start(serial, &socket_name).await;
                    return Err(format!("Failed to accept video socket: {e}"));
                }
                Ok(Err(())) => {
                    log::error!(
                        "[SCRCPY] [{serial}] server process exited during startup — aborting socket wait"
                    );
                    log_scrcpy_server_state(serial, &server_log_path).await;
                    cleanup_failed_start(serial, &socket_name).await;
                    return Err("scrcpy server exited during startup".to_string());
                }
                Err(_) => {
                    log::error!(
                        "[SCRCPY] [{serial}] TIMEOUT waiting for video socket ({}s) — server may not have started",
                        VIDEO_SOCKET_TIMEOUT.as_secs()
                    );
                    log_scrcpy_server_state(serial, &server_log_path).await;
                    cleanup_failed_start(serial, &socket_name).await;
                    return Err(format!(
                        "Timeout waiting for scrcpy video socket ({}s)",
                        VIDEO_SOCKET_TIMEOUT.as_secs()
                    ));
                }
            }
        };

        log::info!(
            "[SCRCPY] [{serial}] video socket connected, waiting for control socket ({}s)...",
            CONTROL_SOCKET_TIMEOUT.as_secs()
        );
        // 7. Accept the control socket (second connection).
        let control_stream: Option<TcpStream> = match tokio::time::timeout(
            CONTROL_SOCKET_TIMEOUT,
            listener.accept(),
        )
        .await
        {
            Ok(Ok((stream, addr))) => {
                log::info!("[SCRCPY] [{serial}] control socket accepted from {addr}");
                Some(stream)
            }
            Ok(Err(e)) => {
                log::warn!(
                    "[SCRCPY] [{serial}] failed to accept control socket: {e} — continuing without control"
                );
                None
            }
            Err(_) => {
                log::warn!(
                    "[SCRCPY] [{serial}] timeout waiting for control socket — continuing without control"
                );
                None
            }
        };

        // 7b. Disable Nagle on both sockets — TCP_NODELAY removes the ~40ms
        // buffering delay on small control messages and on video packets that
        // don't fill an entire segment.
        let mut video_stream = video_stream;
        if let Err(e) = video_stream.set_nodelay(true) {
            log::warn!("[SCRCPY] [{serial}] failed to set TCP_NODELAY on video socket: {e}");
        }
        if let Some(control) = &control_stream
            && let Err(e) = control.set_nodelay(true)
        {
            log::warn!("[SCRCPY] [{serial}] failed to set TCP_NODELAY on control socket: {e}");
        }

        // 7c. Read the 12-byte codec meta header (send_codec_meta=true):
        // u32 codec id + u32 width + u32 height, all big-endian. Failure is a
        // start error — without it we don't know the authoritative video size.
        let mut codec_meta_buf = [0u8; 12];
        let codec_meta = match tokio::time::timeout(
            CODEC_META_TIMEOUT,
            video_stream.read_exact(&mut codec_meta_buf),
        )
        .await
        {
            Ok(Ok(_)) => {
                let meta = parse_codec_meta(&codec_meta_buf);
                log::info!(
                    "[SCRCPY] [{serial}] codec meta: codec_id={:#x} size={}x{}",
                    meta.codec_id,
                    meta.width,
                    meta.height
                );
                meta
            }
            Ok(Err(e)) => {
                log::error!("[SCRCPY] [{serial}] failed to read codec meta: {e}");
                cleanup_failed_start(serial, &socket_name).await;
                return Err(format!("Failed to read scrcpy codec meta: {e}"));
            }
            Err(_) => {
                log::error!(
                    "[SCRCPY] [{serial}] TIMEOUT reading codec meta ({}s)",
                    CODEC_META_TIMEOUT.as_secs()
                );
                cleanup_failed_start(serial, &socket_name).await;
                return Err(format!(
                    "Timeout reading scrcpy codec meta ({}s)",
                    CODEC_META_TIMEOUT.as_secs()
                ));
            }
        };

        // 8. Set up broadcast channel for video packets. The initial receiver
        // is kept on the session so the first subscriber can drain everything
        // buffered since session start (codec config + first keyframe).
        //
        // Capacity 512: at 60 fps that is ~8 s of slack before a stalled
        // subscriber hits `Lagged` and starts dropping reference frames
        // (dropped deltas = visible decode artifacts until the next IDR).
        let (video_tx, initial_rx) = broadcast::channel::<ScrcpyVideoPacket>(512);
        let last_config: Arc<parking_lot::Mutex<Option<ScrcpyVideoPacket>>> =
            Arc::new(parking_lot::Mutex::new(None));

        // 9. Spawn the video reader task.
        let cancel = tokio_util::sync::CancellationToken::new();
        let cancel_clone = cancel.clone();
        let video_tx_clone = video_tx.clone();
        let last_config_clone = Arc::clone(&last_config);
        let serial_clone = serial.to_string();
        log::info!("[SCRCPY] [{serial}] spawning video reader task");
        tokio::spawn(async move {
            read_video_stream(
                video_stream,
                video_tx_clone,
                cancel_clone,
                serial_clone,
                last_config_clone,
            )
            .await;
        });

        log::info!(
            "[SCRCPY] [{serial}] session fully started: {width}x{height} on port {local_port}, control={}",
            control_stream.is_some()
        );

        // The codec-meta header carries the authoritative scaled video size.
        let (scaled_width, scaled_height) = (codec_meta.width, codec_meta.height);
        let (expected_width, expected_height) =
            compute_scaled_video_size(width, height, options.max_size);
        if (scaled_width, scaled_height) != (expected_width, expected_height) {
            log::warn!(
                "[SCRCPY] [{serial}] codec meta size {scaled_width}x{scaled_height} differs from computed {expected_width}x{expected_height} (max_size={})",
                options.max_size
            );
        }
        log::info!(
            "[SCRCPY] [{serial}] scaled video size: {width}x{height} → {scaled_width}x{scaled_height} (max_size={})",
            options.max_size
        );

        Ok(Self {
            serial: serial.to_string(),
            socket_name,
            server_log_path,
            video_width: AtomicU32::new(width),
            video_height: AtomicU32::new(height),
            scaled_width: AtomicU32::new(scaled_width),
            scaled_height: AtomicU32::new(scaled_height),
            video_tx,
            initial_video_rx: parking_lot::Mutex::new(Some(initial_rx)),
            last_config,
            control: Arc::new(Mutex::new(control_stream)),
            cancel,
        })
    }

    /// Subscribe to the video packet stream.
    /// Each subscriber receives raw H.264 Annex B bytes as they arrive.
    ///
    /// The first subscriber receives everything buffered since session start
    /// (including the codec-config packet) via the initial receiver created in
    /// [`start`](Self::start); later subscribers get a live receiver instead,
    /// and are also handed the latest cached codec-config packet (if any) so
    /// they can prime their decoder without waiting for the next config
    /// packet.
    ///
    /// Returns the receiver plus `Some(last_config)` when handing out a fresh
    /// (non-initial) receiver, `None` for the initial receiver (which already
    /// carries the config packet).
    pub fn subscribe_video(
        &self,
    ) -> (
        broadcast::Receiver<ScrcpyVideoPacket>,
        Option<ScrcpyVideoPacket>,
    ) {
        let initial = self.initial_video_rx.lock().take();
        initial.map_or_else(
            || {
                let config = self.last_config.lock().clone();
                (self.video_tx.subscribe(), config)
            },
            |rx| (rx, None),
        )
    }

    /// The latest codec-config packet observed by the reader, if any.
    pub fn last_config_packet(&self) -> Option<ScrcpyVideoPacket> {
        self.last_config.lock().clone()
    }

    /// Send a normalized touch/pointer event to the device via the control socket.
    ///
    /// Coordinates are scaled to the **scaled video size** (not the physical
    /// screen size), because the scrcpy server's PositionMapper compares the
    /// Position's screenSize against the actual video dimensions and silently
    /// drops events that don't match.
    ///
    /// # Errors
    ///
    /// # Panics
    ///
    /// This function uses `as` casts that are safe because:
    /// - x/y are clamped to [0,1], so the result is in [0, scaled_w/h]
    /// - scaled_w/h are u32, so the result fits in u32
    #[expect(
        clippy::as_conversions,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "f32 to u32 cast is safe: x/y clamped to [0,1], result guaranteed ≤ u32::MAX"
    )]
    pub async fn inject_touch(&self, input: LivePreviewTouchInput) -> Result<(), String> {
        let action = input.action.to_scrcpy_action();
        let scaled_w = self.scaled_width.load(Ordering::Relaxed);
        let scaled_h = self.scaled_height.load(Ordering::Relaxed);
        // x/y are clamped to [0,1], result is in [0, scaled_w/h] ≤ u32::MAX.
        let pointer_x = (input.x.clamp(0.0, 1.0) * scaled_w as f32).round() as u32;
        let pointer_y = (input.y.clamp(0.0, 1.0) * scaled_h as f32).round() as u32;
        let pressure: u16 = match input.action {
            TouchAction::Down | TouchAction::Move => 0xFFFF,
            TouchAction::Up | TouchAction::Cancel => 0,
        };
        let msg = encode_inject_touch_event(
            action,
            POINTER_ID_GENERIC_FINGER,
            pointer_x,
            pointer_y,
            scaled_w,
            scaled_h,
            pressure,
            1,                                // actionButton = primary
            if pressure > 0 { 1 } else { 0 }, // buttons = primary if pressed
        );
        self.send_control(&msg).await
    }

    /// Send a "back" key press to the device (ACTION_DOWN + ACTION_UP).
    /// # Errors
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
    /// # Errors
    pub async fn inject_home(&self) -> Result<(), String> {
        log::debug!(
            "[SCRCPY] [{}] control: home (KEYCODE_HOME=3) — sending ACTION_DOWN+UP",
            self.serial
        );
        self.inject_keycode_press(KEYCODE_HOME).await
    }

    /// Send a "recent apps" key press to the device (ACTION_DOWN + ACTION_UP).
    /// # Errors
    pub async fn inject_app_switch(&self) -> Result<(), String> {
        log::debug!(
            "[SCRCPY] [{}] control: recent apps (KEYCODE_APP_SWITCH=187) — sending ACTION_DOWN+UP",
            self.serial
        );
        self.inject_keycode_press(KEYCODE_APP_SWITCH).await
    }

    /// Send a "power" key press to the device (ACTION_DOWN + ACTION_UP).
    /// Toggles the screen on/off.
    /// # Errors
    pub async fn inject_power(&self) -> Result<(), String> {
        log::debug!(
            "[SCRCPY] [{}] control: power (KEYCODE_POWER=26) — sending ACTION_DOWN+UP (toggles screen)",
            self.serial
        );
        self.inject_keycode_press(KEYCODE_POWER).await
    }

    /// Send a "volume up" key press to the device (ACTION_DOWN + ACTION_UP).
    /// # Errors
    pub async fn inject_volume_up(&self) -> Result<(), String> {
        log::debug!(
            "[SCRCPY] [{}] control: volume up (KEYCODE_VOLUME_UP=24) — sending ACTION_DOWN+UP",
            self.serial
        );
        self.inject_keycode_press(KEYCODE_VOLUME_UP).await
    }

    /// Send a "volume down" key press to the device (ACTION_DOWN + ACTION_UP).
    /// # Errors
    pub async fn inject_volume_down(&self) -> Result<(), String> {
        log::debug!(
            "[SCRCPY] [{}] control: volume down (KEYCODE_VOLUME_DOWN=25) — sending ACTION_DOWN+UP",
            self.serial
        );
        self.inject_keycode_press(KEYCODE_VOLUME_DOWN).await
    }

    /// Send a "screenshot" key press to the device (ACTION_DOWN + ACTION_UP).
    /// Triggers Android's built-in screenshot (KEYCODE_SYSRQ = 120).
    /// # Errors
    pub async fn inject_screenshot(&self) -> Result<(), String> {
        log::debug!(
            "[SCRCPY] [{}] control: screenshot (KEYCODE_SYSRQ=120) — sending ACTION_DOWN+UP",
            self.serial
        );
        self.inject_keycode_press(KEYCODE_SYSRQ).await
    }

    /// Cancellation token fired when this session is stopped or dropped —
    /// lets stream consumers detect a session restart without polling the
    /// registry for a replacement session.
    pub fn cancel_token(&self) -> tokio_util::sync::CancellationToken {
        self.cancel.clone()
    }

    /// Rotate the device screen (toggles between portrait and landscape).
    /// # Errors
    pub async fn rotate_device(&self) -> Result<(), String> {
        log::debug!(
            "[SCRCPY] [{}] control: rotate device (TYPE_ROTATE_DEVICE=0x0A) — sending toggle",
            self.serial
        );
        self.send_control(&encode_rotate_device()).await
    }

    /// Turn the device screen on.
    /// # Errors
    pub async fn screen_on(&self) -> Result<(), String> {
        log::debug!(
            "[SCRCPY] [{}] control: screen on (TYPE_SET_SCREEN_POWER_MODE=0x09, mode=ON=1)",
            self.serial
        );
        self.send_control(&encode_set_screen_power_mode(SCREEN_POWER_MODE_ON))
            .await
    }

    /// Turn the device screen off.
    /// # Errors
    pub async fn screen_off(&self) -> Result<(), String> {
        log::debug!(
            "[SCRCPY] [{}] control: screen off (TYPE_SET_SCREEN_POWER_MODE=0x09, mode=OFF=0)",
            self.serial
        );
        self.send_control(&encode_set_screen_power_mode(SCREEN_POWER_MODE_OFF))
            .await
    }

    /// Send a single keycode as a key press (ACTION_DOWN + ACTION_UP).
    /// # Errors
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
    /// # Errors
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
    /// # Errors
    pub async fn stop(&self) -> Result<(), String> {
        self.cancel.cancel();
        // Close the control socket.
        {
            let mut guard = self.control.lock().await;
            *guard = None;
        }
        // Kill the scrcpy-server process on the device and remove the ADB
        // reverse tunnel. All ADB I/O is blocking — offload it to a blocking
        // thread so the tokio worker stays free.
        let serial = self.serial.clone();
        let reverse_spec = format!("localabstract:{}", self.socket_name);
        let rm_log = self.server_log_path.clone();
        let _ = tokio::task::spawn_blocking(move || {
            if let Ok(manager) = AdbManager::new() {
                // Kill the scrcpy server process by its class name to avoid
                // leaving zombie processes on the device, and drop the
                // session's server log file.
                let _ = manager.shell(
                    Some(&serial),
                    &format!(
                        "pkill -f com.genymobile.scrcpy.Server 2>/dev/null; rm -f '{rm_log}' 2>/dev/null; true"
                    ),
                );
                let _ = manager.reverse_remove(Some(&serial), &reverse_spec);
            }
        })
        .await;
        log::info!("Scrcpy session stopped for {}", self.serial);
        Ok(())
    }
}

impl Drop for ScrcpySession {
    fn drop(&mut self) {
        self.cancel.cancel();
    }
}

/// `pts_and_flags` bit 63 — marks a non-media codec-config packet
/// (scrcpy v3.1 `Streamer.PACKET_FLAG_CONFIG`).
const PACKET_FLAG_CONFIG: u64 = 1 << 63;
/// `pts_and_flags` bit 62 — marks a key frame
/// (scrcpy v3.1 `Streamer.PACKET_FLAG_KEY_FRAME`).
const PACKET_FLAG_KEY_FRAME: u64 = 1 << 62;

/// Parsed 12-byte scrcpy frame header (`send_frame_meta=true`):
/// `u64 pts_and_flags` BE followed by `u32 packet_size` BE.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct FrameHeader {
    /// `true` when `PACKET_FLAG_CONFIG` is set (codec-config packet —
    /// for H.264 it carries SPS+PPS together, Annex B).
    config: bool,
    /// `true` when `PACKET_FLAG_KEY_FRAME` is set.
    keyframe: bool,
    /// Byte length of the payload that follows the header.
    size: usize,
}

/// Parse a 12-byte scrcpy frame header.
fn parse_frame_header(header: &[u8; 12]) -> FrameHeader {
    // SAFETY: header is &[u8; 12], slices are valid 8 and 4 byte subarrays.
    let pts_and_flags = u64::from_be_bytes(header[0..8].try_into().expect("slice is 8 bytes"));
    let size = usize::try_from(u32::from_be_bytes(
        header[8..12].try_into().expect("slice is 4 bytes"),
    ))
    .unwrap_or(usize::MAX);
    FrameHeader {
        config: pts_and_flags & PACKET_FLAG_CONFIG != 0,
        keyframe: pts_and_flags & PACKET_FLAG_KEY_FRAME != 0,
        size,
    }
}

/// Parsed 12-byte scrcpy codec-meta header (`send_codec_meta=true`):
/// `u32 codec_id` + `u32 width` + `u32 height`, all big-endian
/// (scrcpy v3.1 `Streamer.writeVideoHeader`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct CodecMeta {
    /// H.264 codec identifier from the device stream.
    codec_id: u32,
    /// Scaled video width from the codec-meta header.
    width: u32,
    /// Scaled video height from the codec-meta header.
    height: u32,
}

/// Parse a 12-byte scrcpy codec-meta header.
fn parse_codec_meta(buf: &[u8; 12]) -> CodecMeta {
    CodecMeta {
        codec_id: u32::from_be_bytes(buf[0..4].try_into().expect("slice is 4 bytes")),
        width: u32::from_be_bytes(buf[4..8].try_into().expect("slice is 4 bytes")),
        height: u32::from_be_bytes(buf[8..12].try_into().expect("slice is 4 bytes")),
    }
}

/// Upper sanity bound on a scrcpy frame packet — a valid H.264 packet at
/// 768px@30fps is far below this.
const MAX_PACKET_SIZE: usize = 64 * 1024 * 1024;

/// Read one complete scrcpy packet: 12-byte frame header + `size` payload
/// bytes. Returns the packet wrapped in the frontend framing
/// `[kind, keyframe] ++ payload` (kind 0 = config, 1 = data).
async fn read_frame_packet(
    stream: &mut TcpStream,
    serial: &str,
) -> Result<ScrcpyVideoPacket, String> {
    let mut header = [0u8; 12];
    stream
        .read_exact(&mut header)
        .await
        .map_err(|e| format!("frame header read failed: {e}"))?;
    let header = parse_frame_header(&header);
    if header.size == 0 || header.size > MAX_PACKET_SIZE {
        return Err(format!(
            "[SCRCPY] [{serial}] invalid frame size {} (config={}, keyframe={})",
            header.size, header.config, header.keyframe
        ));
    }
    let mut packet = vec![0u8; 2 + header.size];
    packet[0] = u8::from(!header.config);
    packet[1] = u8::from(header.keyframe);
    stream
        .read_exact(&mut packet[2..])
        .await
        .map_err(|e| format!("frame payload read failed: {e}"))?;
    Ok(ScrcpyVideoPacket {
        data: packet.into(),
    })
}

/// Background task: read scrcpy-framed video packets from the video socket
/// and broadcast them to subscribers. Runs until the cancellation token is
/// triggered or the socket is closed.
///
/// With `send_frame_meta=true`, each packet is prefixed by a 12-byte header
/// (u64 `pts_and_flags` + u32 size, big-endian). The flag bits tell us
/// config/keyframe *per packet*, so packets are forwarded whole — no Annex B
/// start-code scanning, and no one-frame delay waiting for the next start
/// code.
async fn read_video_stream(
    mut stream: TcpStream,
    video_tx: broadcast::Sender<ScrcpyVideoPacket>,
    cancel: tokio_util::sync::CancellationToken,
    serial: String,
    last_config: Arc<parking_lot::Mutex<Option<ScrcpyVideoPacket>>>,
) {
    let mut packet_count: u64 = 0;
    let mut total_bytes: u64 = 0;

    log::info!("[SCRCPY] [{serial}] video reader task started — reading frame-meta packets");

    loop {
        tokio::select! {
            biased;
            _ = cancel.cancelled() => {
                log::info!("[SCRCPY] [{serial}] video reader cancelled (packets={packet_count}, bytes={total_bytes})");
                break;
            }
            result = read_frame_packet(&mut stream, &serial) => {
                match result {
                    Ok(packet) => {
                        packet_count += 1;
                        total_bytes += u64::try_from(packet.data.len()).unwrap_or(u64::MAX);



                        if packet_count <= 5 || packet_count.is_multiple_of(100) {
                            log::debug!(
                                "[SCRCPY] [{serial}] video packet #{packet_count}: {} bytes (kind={}, keyframe={})",
                                packet.data.len() - 2,
                                packet.data[0],
                                packet.data[1]
                            );
                        }
                        // Cache the codec-config packet so late subscribers can
                        // prime their decoder (packet kind 0 = config).
                        if packet.data[0] == 0 {
                            *last_config.lock() = Some(packet.clone());
                        }
                        // A session starts reading before the first frontend
                        // subscriber attaches; broadcast delivers subsequent
                        // packets once subscribed, so a send error (no active
                        // receivers) is not fatal — keep reading. The reader
                        // exits only on cancellation or stream end.
                        let _ = video_tx.send(packet);
                    }
                    Err(e) => {
                        // EOF or a broken stream ends the reader — cancel the
                        // session token so stream pumps treat the session as
                        // dead (wait for a replacement, then reap it) instead
                        // of blocking forever on a broadcast that never sends.
                        log::info!("[SCRCPY] [{serial}] video stream ended: {e} (packets={packet_count}, bytes={total_bytes})");
                        cancel.cancel();
                        break;
                    }
                }
            }
        }
    }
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
    // `wm size` prints "Physical size: WxH" plus "Override size: WxH" when a
    // size override is active — the override is the effective display size.
    let mut physical = None;
    for line in output.lines() {
        let is_override = line.contains("Override size:");
        if !is_override && !line.contains("Physical size:") {
            continue;
        }
        let Some((_, dims)) = line.split_once(':') else {
            continue;
        };
        let dims: Vec<u32> = dims
            .trim()
            .split('x')
            .filter_map(|s| s.trim().parse().ok())
            .collect();
        if dims.len() != 2 {
            continue;
        }
        if is_override {
            return Some((dims[0], dims[1]));
        }
        physical = Some((dims[0], dims[1]));
    }
    physical
}

/// Granular startup phase of a live-preview session — surfaced to the
/// admin UI while a preview is being established (e.g. a still-booting
/// emulator), instead of a bare "connecting" state.
#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum ScrcpyStartupPhase {
    /// The serial is not visible to ADB yet — the emulator is still
    /// registering with the ADB server (`offline` or not listed).
    WaitingForDevice,
    /// ADB sees the device but Android has not finished booting
    /// (`sys.boot_completed` is still 0).
    Booting,
    /// Device ready — pushing the scrcpy server, opening the tunnel
    /// and connecting the video/control sockets.
    Starting,
    /// Session startup failed — `detail` carries the error message.
    Error,
}

/// Startup progress of a live-preview session for one device serial.
/// Present only while a `start` is in flight (or after it failed) — the
/// entry is cleared once the session registers.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ScrcpyStartupStatus {
    /// Current startup phase.
    pub phase: ScrcpyStartupPhase,
    /// Optional detail — the failure message for
    /// [`ScrcpyStartupPhase::Error`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    /// When the start attempt began. A freshly launched emulator may take
    /// a couple of minutes to register its serial in adb — stale-detection
    /// must not reap a still-waiting session during that window.
    #[serde(skip_serializing)]
    pub started_at: std::time::Instant,
}

/// Per-device scrcpy session status for the admin UI.
#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ScrcpySessionStatus {
    /// Physical video width reported by the device at session start.
    pub width: u32,
    /// Physical video height reported by the device at session start.
    pub height: u32,
    /// Version of the scrcpy server pushed to the device.
    pub version: String,
}

/// Registry of active Live Preview sessions, keyed by device serial.
#[derive(Debug)]
pub struct ScrcpySessionManager {
    /// Active sessions keyed by device serial.
    sessions: Arc<Mutex<HashMap<String, Arc<ScrcpySession>>>>,
    /// Per-serial locks serializing `start`/`stop` for one device.
    start_locks: Arc<Mutex<HashMap<String, Arc<Mutex<()>>>>>,
    /// Set by `stop_all` so an in-flight `start` cannot register a session
    /// after shutdown has drained the map.
    shutdown: AtomicBool,
    /// Serial → status mirror of `sessions`, readable without `await`.
    statuses: Arc<parking_lot::Mutex<HashMap<String, ScrcpySessionStatus>>>,
    /// Serial → granular startup progress for in-flight `start` calls —
    /// lets the admin UI show "waiting for device" / "emulator booting"
    /// instead of a bare connecting spinner. Cleared on success/stop,
    /// kept on failure so the panel can show what went wrong.
    startup: Arc<parking_lot::Mutex<HashMap<String, ScrcpyStartupStatus>>>,
    /// Serial → user-chosen stream options applied at session start; kept
    /// across restarts (rotate, options change) and reused until changed.
    options: Arc<Mutex<HashMap<String, ScrcpyStreamOptions>>>,
    /// Fired whenever the `sessions` map changes (insert or remove), so a
    /// stream pump waiting for a replacement session wakes immediately
    /// instead of polling `get` in a loop.
    session_changes: Notify,
    /// Serial → cancellation token of the *current* video-forwarding pump.
    /// A new `start_live_preview` call for the same serial replaces the
    /// token, cancelling the superseded pump so only one task forwards
    /// frames per serial (prevents duplicated sends over stale channels).
    stream_pumps: Mutex<HashMap<String, CancellationToken>>,
    /// Serials whose session was stopped permanently via the public
    /// [`stop`](Self::stop) (user closed the preview, e2e stop command).
    /// A stream pump waiting for a replacement session checks this to exit
    /// immediately instead of lingering for the restart window. Internal
    /// restarts (rotate, options change) do NOT mark — they re-register a
    /// session moments later. Cleared by `start`.
    stop_marks: Mutex<HashSet<String>>,
    /// Serials whose device already holds the bundled scrcpy-server JAR.
    /// The file persists in `/data/local/tmp`, so session restarts (option
    /// changes, rotation, reconnect) skip the push. Cleared for a serial
    /// when its start fails — the JAR may have been wiped after all.
    jar_on_device: parking_lot::Mutex<HashSet<String>>,
    /// Monotonic counter per serial for `set_options` debouncing — the
    /// newest writer is the only one allowed to restart the session.
    options_epoch: parking_lot::Mutex<HashMap<String, u64>>,
}

impl Default for ScrcpySessionManager {
    fn default() -> Self {
        Self::new()
    }
}

impl ScrcpySessionManager {
    /// new function.
    pub fn new() -> Self {
        log::trace!("[scrcpy_manager::ScrcpySessionManager::new] entered");
        Self {
            sessions: Arc::new(Mutex::new(HashMap::new())),
            start_locks: Arc::new(Mutex::new(HashMap::new())),
            shutdown: AtomicBool::new(false),
            statuses: Arc::new(parking_lot::Mutex::new(HashMap::new())),
            startup: Arc::new(parking_lot::Mutex::new(HashMap::new())),
            options: Arc::new(Mutex::new(HashMap::new())),
            session_changes: Notify::new(),
            stream_pumps: Mutex::new(HashMap::new()),
            stop_marks: Mutex::new(HashSet::new()),
            jar_on_device: parking_lot::Mutex::new(HashSet::new()),
            options_epoch: parking_lot::Mutex::new(HashMap::new()),
        }
    }

    /// Notified whenever the sessions map changes — stream pumps waiting for
    /// a replacement session (restart) sleep on this instead of polling.
    pub fn session_notified(&self) -> tokio::sync::futures::Notified<'_> {
        self.session_changes.notified()
    }

    /// Register a new stream-forwarding pump for `serial`, cancelling the
    /// previous one (if any). Returns the token the new pump must select on;
    /// when it fires, the pump exits WITHOUT stopping the session — the
    /// newer pump owns it now.
    pub async fn register_pump(&self, serial: &str) -> CancellationToken {
        let mut pumps = self.stream_pumps.lock().await;
        let token = CancellationToken::new();
        if let Some(old) = pumps.insert(serial.to_string(), token.clone()) {
            old.cancel();
        }
        token
    }

    /// True when the serial's session was stopped permanently (user closed
    /// the preview) and no new session has been started since.
    pub async fn was_stopped(&self, serial: &str) -> bool {
        self.stop_marks.lock().await.contains(serial)
    }

    /// Synchronous snapshot of the session status for one serial — `None`
    /// when no live-preview session is active for the device.
    pub fn status(&self, serial: &str) -> Option<ScrcpySessionStatus> {
        self.statuses.lock().get(serial).cloned()
    }

    /// Synchronous snapshot of the startup progress for one serial — `None`
    /// when no preview start is in flight (or last start was cleaned up).
    pub fn startup_status(&self, serial: &str) -> Option<ScrcpyStartupStatus> {
        self.startup.lock().get(serial).cloned()
    }

    /// Serials holding a live preview session (or an in-flight start) that
    /// are absent from `present` — e.g. the emulator was killed or the
    /// device unplugged while a preview ran. Callers should [`stop`](Self::stop)
    /// each so waiting stream pumps exit and the UI settles.
    pub async fn stale_serials(&self, present: &HashSet<String>) -> Vec<String> {
        let mut tracked: Vec<String> = self.sessions.lock().await.keys().cloned().collect();
        for (serial, status) in self.startup.lock().iter() {
            // Grace: a start still inside its device-readiness window must
            // not be reaped — a freshly launched emulator hasn't registered
            // its serial in adb yet, which looks identical to "gone".
            if status.started_at.elapsed() >= DEVICE_READY_TIMEOUT && !tracked.contains(serial) {
                tracked.push(serial.clone());
            }
        }
        tracked.retain(|s| !present.contains(s));
        tracked
    }

    /// Record a startup phase transition and wake status listeners
    /// (`snapshot_broadcaster` relays it into the next UI snapshot).
    fn set_startup(&self, serial: &str, phase: ScrcpyStartupPhase, detail: Option<String>) {
        self.startup
            .lock()
            .entry(serial.to_string())
            .and_modify(|s| {
                s.phase = phase;
                s.detail.clone_from(&detail);
            })
            .or_insert_with(|| ScrcpyStartupStatus {
                phase,
                detail,
                started_at: std::time::Instant::now(),
            });
        self.session_changes.notify_waiters();
    }

    /// Drop the startup entry once the session registers (or is stopped) —
    /// the regular `status` mirror takes over from there.
    fn clear_startup(&self, serial: &str) {
        if self.startup.lock().remove(serial).is_some() {
            self.session_changes.notify_waiters();
        }
    }

    /// The per-serial lock that serializes `start`/`stop` for one device.
    async fn serial_lock(&self, serial: &str) -> Arc<Mutex<()>> {
        Arc::clone(
            self.start_locks
                .lock()
                .await
                .entry(serial.to_string())
                .or_default(),
        )
    }

    /// Start (or reuse) the scrcpy session for the given device serial.
    ///
    /// Returns the live `Arc<ScrcpySession>` — callers must use it directly
    /// rather than re-fetching with [`get`](Self::get): a `stop` queued on
    /// the per-serial lock can remove the session between `start` returning
    /// and a subsequent `get`, which would produce a spurious
    /// "session not found after start" error.
    ///
    /// # Errors
    ///
    /// Returns `Err` if the manager is shutting down, the ADB manager cannot be initialised, or the scrcpy session fails to start.
    pub async fn start(&self, serial: &str) -> Result<Arc<ScrcpySession>, String> {
        log::trace!("[scrcpy_manager::ScrcpySessionManager::start] entered with serial={serial:?}");
        // A manually-disconnected device must not start a session: the
        // stale-serial reaper treats it as gone and would kill the fresh
        // session seconds after this expensive startup completes.
        if let Some(diagnostics) = crate::diagnostics::Diagnostics::try_global()
            && diagnostics.manual_disconnects().await.contains(serial)
        {
            return Err(format!(
                "{serial} is disconnected — reconnect the session to preview it"
            ));
        }
        // Serialize against concurrent start/stop for this serial.
        let serial_lock = self.serial_lock(serial).await;
        let _guard = serial_lock.lock().await;
        // A new start supersedes any earlier permanent stop for this serial.
        self.stop_marks.lock().await.remove(serial);
        // Check if a session already exists for this serial.
        {
            let sessions = self.sessions.lock().await;
            if let Some(existing) = sessions.get(serial) {
                log::info!(
                    "[scrcpy_manager::ScrcpySessionManager::start] reusing existing session for {serial:?} ({}x{})",
                    existing.video_width.load(Ordering::Relaxed),
                    existing.video_height.load(Ordering::Relaxed)
                );
                return Ok(Arc::clone(existing));
            }
        }
        if self.shutdown.load(Ordering::SeqCst) {
            return Err("Scrcpy session manager is shutting down".to_string());
        }
        let manager = AdbManager::new().map_err(|e| {
            log::error!(
                "[scrcpy_manager::ScrcpySessionManager::start] AdbManager::new() failed: {e}"
            );
            e
        })?;
        let options = self
            .options
            .lock()
            .await
            .get(serial)
            .copied()
            .unwrap_or_default();
        log::debug!(
            "[scrcpy_manager::ScrcpySessionManager::start] calling ScrcpySession::start for {serial:?} (options={options:?})"
        );
        // Mirror granular startup progress into `startup` so the admin UI
        // can show which stage a slow preview start is in (a booting
        // emulator can sit in "waiting for device" for over a minute).
        self.set_startup(serial, ScrcpyStartupPhase::WaitingForDevice, None);
        let startup_map = Arc::clone(&self.startup);
        let changes = &self.session_changes;
        let mut on_phase = |phase: ScrcpyStartupPhase, detail: Option<String>| {
            startup_map
                .lock()
                .entry(serial.to_string())
                .and_modify(|s| {
                    s.phase = phase;
                    s.detail.clone_from(&detail);
                })
                .or_insert_with(|| ScrcpyStartupStatus {
                    phase,
                    detail,
                    started_at: std::time::Instant::now(),
                });
            changes.notify_waiters();
        };
        let jar = if self.jar_on_device.lock().contains(serial) {
            ServerJar::Reuse
        } else {
            ServerJar::Push
        };
        let attempt = ScrcpySession::start(&manager, serial, &options, &mut on_phase, jar).await;
        // A video-socket timeout is often a slow `app_process` startup that
        // just missed the deadline — or a server that aborted because its
        // CLASSPATH jar was deleted from the device (a server started without
        // `cleanup=false` removes the jar on exit). Re-push the jar on the
        // transparent retry so both cases recover instead of surfacing a hard
        // error.
        let attempt = match attempt {
            Err(err)
                if err.starts_with("Timeout waiting for scrcpy video socket")
                    || err.starts_with("scrcpy server exited during startup") =>
            {
                log::warn!(
                    "[scrcpy_manager::ScrcpySessionManager::start] {serial:?}: {err} — retrying session start once (re-pushing JAR)"
                );
                ScrcpySession::start(&manager, serial, &options, &mut on_phase, ServerJar::Push)
                    .await
            }
            other => other,
        };
        let session = match attempt {
            Ok(session) => session,
            Err(err) => {
                // The skipped push may have been wrong — the JAR could have
                // been wiped from the device. Re-push on the next attempt.
                self.jar_on_device.lock().remove(serial);
                // Keep the failure visible until the next start/stop clears it.
                self.set_startup(serial, ScrcpyStartupPhase::Error, Some(err.clone()));
                return Err(err);
            }
        };
        self.jar_on_device.lock().insert(serial.to_string());
        self.clear_startup(serial);
        log::debug!(
            "[scrcpy_manager::ScrcpySessionManager::start] ScrcpySession::start returned Ok for {serial:?}"
        );
        // Share host internet runs detached — a bounced Wi‑Fi or a stalled
        // `svc` shell must not delay the preview stream.
        if options.share_host_internet {
            tokio::spawn(share_host_internet(serial.to_string()));
        }
        self.statuses.lock().insert(
            serial.to_string(),
            ScrcpySessionStatus {
                width: session.video_width.load(Ordering::Relaxed),
                height: session.video_height.load(Ordering::Relaxed),
                version: SCRCPY_SERVER_VERSION.to_string(),
            },
        );
        let session = Arc::new(session);
        self.sessions
            .lock()
            .await
            .insert(serial.to_string(), Arc::clone(&session));
        self.session_changes.notify_waiters();
        log::info!(
            "[scrcpy_manager::ScrcpySessionManager::start] session registered for {serial:?}"
        );
        Ok(session)
    }

    /// Stop the scrcpy session for the given device serial, if running.
    ///
    /// Marks the serial as permanently stopped: a stream pump waiting for a
    /// replacement session exits immediately instead of lingering for the
    /// restart window. Internal restarts use [`stop_for_restart`](Self::stop_for_restart),
    /// which does not mark.
    ///
    /// # Errors
    ///
    /// Returns `Err` if the session exists but fails to stop cleanly.
    pub async fn stop(&self, serial: &str) -> Result<(), String> {
        self.stop_marks.lock().await.insert(serial.to_string());
        self.stop_session(serial).await
    }

    /// Remove and stop the session without marking the serial — used by
    /// internal restarts (rotate, stream-options change) that re-register a
    /// replacement session right away, so waiting stream pumps resubscribe
    /// instead of exiting.
    async fn stop_for_restart(&self, serial: &str) -> Result<(), String> {
        self.stop_session(serial).await
    }

    /// Shared stop body: serialize against in-flight `start`, remove the
    /// session, wake waiting pumps, and release device resources.
    async fn stop_session(&self, serial: &str) -> Result<(), String> {
        log::trace!("[scrcpy_manager::ScrcpySessionManager::stop] entered with serial={serial:?}");
        // Serialize against an in-flight `start`: a stop issued while a session
        // is still starting waits for it and then removes the freshly
        // registered session, instead of silently no-oping and leaving the
        // preview running after the user asked to stop it.
        let serial_lock = self.serial_lock(serial).await;
        let _guard = serial_lock.lock().await;
        let session = self.sessions.lock().await.remove(serial);
        self.statuses.lock().remove(serial);
        self.startup.lock().remove(serial);
        self.session_changes.notify_waiters();
        if let Some(session) = session {
            session.stop().await?;
        } else {
            log::debug!(
                "[scrcpy_manager::ScrcpySessionManager::stop] no session found for {serial:?}"
            );
        }
        Ok(())
    }

    /// Return the active scrcpy session for the serial, if any.
    pub async fn get(&self, serial: &str) -> Option<Arc<ScrcpySession>> {
        log::trace!("[scrcpy_manager::ScrcpySessionManager::get] entered with serial={serial:?}");
        self.sessions.lock().await.get(serial).cloned()
    }

    /// Stream options currently stored for the serial (defaults when the
    /// user never changed them).
    pub async fn get_options(&self, serial: &str) -> ScrcpyStreamOptions {
        self.options
            .lock()
            .await
            .get(serial)
            .copied()
            .unwrap_or_default()
    }

    /// Store new stream options for the serial. When a session is live it is
    /// restarted (stop+start, like `rotate_device`) so the new encoder
    /// parameters take effect — the streaming pump re-subscribes to the
    /// replacement session over the same frontend channel.
    ///
    /// # Errors
    ///
    /// Returns `Err` if the session restart fails.
    pub async fn set_options(
        &self,
        serial: &str,
        mut options: ScrcpyStreamOptions,
    ) -> Result<(), String> {
        let previous = self
            .options
            .lock()
            .await
            .insert(serial.to_string(), options);
        if previous == Some(options) {
            return Ok(());
        }
        // The latest setting governs `-dns-server` on future AVD launches
        // (the serial is unknown at launch time, so this is global).
        crate::emulator::set_share_host_internet(options.share_host_internet);
        if self.get(serial).await.is_none() {
            return Ok(());
        }
        // Debounce bursts of option updates (a settings-slider drag emits
        // several calls per second): each write bumps an epoch and only the
        // newest writer gets to restart the session — every restart costs a
        // server spawn.
        let epoch = {
            let mut epochs = self.options_epoch.lock();
            let next = epochs.get(serial).copied().unwrap_or(0) + 1;
            epochs.insert(serial.to_string(), next);
            next
        };
        tokio::time::sleep(SET_OPTIONS_DEBOUNCE).await;
        if self.options_epoch.lock().get(serial) != Some(&epoch) {
            // A newer update arrived during the quiet period — it owns the
            // restart.
            return Ok(());
        }
        // The preview may have been closed during the debounce — don't
        // resurrect it.
        if self.get(serial).await.is_none() {
            return Ok(());
        }
        options = self
            .options
            .lock()
            .await
            .get(serial)
            .copied()
            .unwrap_or(options);
        log::info!(
            "[scrcpy_manager] set_options: restarting session for {serial:?} with {options:?}"
        );
        self.stop_for_restart(serial).await?;
        if let Err(e) = self.start(serial).await {
            // Roll back so the next start doesn't repeat a failing config.
            match previous {
                Some(prev) => self.options.lock().await.insert(serial.to_string(), prev),
                None => self.options.lock().await.remove(serial),
            };
            return Err(e);
        }
        Ok(())
    }

    /// Forward a touch input to the device through the session control socket.
    ///
    /// # Errors
    ///
    /// Returns `Err` if no active session exists for the serial or the control message cannot be sent.
    pub async fn inject_touch(
        &self,
        serial: &str,
        input: LivePreviewTouchInput,
    ) -> Result<(), String> {
        log::trace!(
            "[scrcpy_manager::ScrcpySessionManager::inject_touch] entered with serial={serial:?}"
        );
        if let Some(session) = self.session_or_starting(serial).await {
            session.inject_touch(input).await
        } else {
            log::error!(
                "[scrcpy_manager::ScrcpySessionManager::inject_touch] no active session for {serial:?}"
            );
            Err(format!("No active scrcpy session for {serial}"))
        }
    }

    /// Send a BACK key press through the session control socket.
    ///
    /// # Errors
    ///
    /// Returns `Err` if no active session exists for the serial or the control message cannot be sent.
    pub async fn inject_back(&self, serial: &str) -> Result<(), String> {
        log::trace!(
            "[scrcpy_manager::ScrcpySessionManager::inject_back] entered with serial={serial:?}"
        );
        if let Some(session) = self.session_or_starting(serial).await {
            session.inject_back().await
        } else {
            log::error!(
                "[scrcpy_manager::ScrcpySessionManager::inject_back] no active session for {serial:?}"
            );
            Err(format!("No active scrcpy session for {serial}"))
        }
    }

    /// Send a HOME key press through the session control socket.
    ///
    /// # Errors
    ///
    /// Returns `Err` if no active session exists for the serial or the control message cannot be sent.
    pub async fn inject_home(&self, serial: &str) -> Result<(), String> {
        log::debug!("[scrcpy_manager] inject_home: serial={serial:?}");
        let session = self.get_session(serial).await?;
        session.inject_home().await
    }

    /// Send an APP_SWITCH key press through the session control socket.
    ///
    /// # Errors
    ///
    /// Returns `Err` if no active session exists for the serial or the control message cannot be sent.
    pub async fn inject_app_switch(&self, serial: &str) -> Result<(), String> {
        log::debug!("[scrcpy_manager] inject_app_switch: serial={serial:?}");
        let session = self.get_session(serial).await?;
        session.inject_app_switch().await
    }

    /// Toggle device power through the session control socket.
    ///
    /// # Errors
    ///
    /// Returns `Err` if no active session exists for the serial or the control message cannot be sent.
    pub async fn inject_power(&self, serial: &str) -> Result<(), String> {
        log::debug!("[scrcpy_manager] inject_power: serial={serial:?}");
        let session = self.get_session(serial).await?;
        session.inject_power().await
    }

    /// Send a VOLUME_UP key press through the session control socket.
    ///
    /// # Errors
    ///
    /// Returns `Err` if no active session exists for the serial or the control message cannot be sent.
    pub async fn inject_volume_up(&self, serial: &str) -> Result<(), String> {
        log::debug!("[scrcpy_manager] inject_volume_up: serial={serial:?}");
        let session = self.get_session(serial).await?;
        session.inject_volume_up().await
    }

    /// Send a VOLUME_DOWN key press through the session control socket.
    ///
    /// # Errors
    ///
    /// Returns `Err` if no active session exists for the serial or the control message cannot be sent.
    pub async fn inject_volume_down(&self, serial: &str) -> Result<(), String> {
        log::debug!("[scrcpy_manager] inject_volume_down: serial={serial:?}");
        let session = self.get_session(serial).await?;
        session.inject_volume_down().await
    }

    /// Request a screenshot through the session control socket.
    ///
    /// # Errors
    ///
    /// Returns `Err` if no active session exists for the serial or the control message cannot be sent.
    pub async fn inject_screenshot(&self, serial: &str) -> Result<(), String> {
        log::debug!("[scrcpy_manager] inject_screenshot: serial={serial:?}");
        let session = self.get_session(serial).await?;
        session.inject_screenshot().await
    }

    /// Rotate the display by swapping the wm size dimensions (the scrcpy encoder restarts at the new size).
    ///
    /// # Errors
    ///
    /// Returns `Err` if the display size cannot be read, wm size fails, or the blocking task cannot be joined.
    pub async fn rotate_device(&self, serial: &str) -> Result<(), String> {
        log::debug!("[scrcpy_manager] rotate_device: serial={serial:?}");
        // `adb emu rotate` only flips the sensor orientation: on headless
        // emulators (-no-window) the display's real size stays portrait, so
        // Android renders the rotated UI letterboxed inside the same buffer —
        // the preview keeps portrait dims with black bars instead of rotating.
        // `wm size WxH` swaps the display size itself. Clearing the
        // rotation settings first removes any leftover logical override
        // (e.g. from a previous `emu rotate`) so it can't re-letterbox the
        // content inside the swapped size.
        //
        // The running scrcpy server does NOT follow the `wm size` change: it
        // keeps the capture surface at the size negotiated at session start
        // and SurfaceFlinger letterboxes the rotated composition into it —
        // the preview shows a shrunken stream with black bars (or stalls
        // while the on-device encoder wedges on the size change). The scrcpy
        // control-message rotate (TYPE_ROTATE_DEVICE) is a no-op on Android
        // 16. So once the display size is swapped, the session is restarted:
        // a fresh server negotiates the video at the new dimensions and the
        // streaming pump re-subscribes to the replacement session over the
        // same frontend channel.
        let serial_owned = serial.to_string();
        let (new_w, new_h) = tokio::task::spawn_blocking(move || -> Result<(u32, u32), String> {
            let manager = AdbManager::new()?;
            let out = manager.shell(Some(&serial_owned), "wm size");
            let (w, h) = out
                .output
                .as_deref()
                .and_then(parse_screen_size)
                .ok_or_else(|| {
                    format!(
                        "Cannot read display size: {}",
                        out.error.unwrap_or_else(|| "no output".to_string())
                    )
                })?;
            let _ = manager.shell(
                Some(&serial_owned),
                "settings put system accelerometer_rotation 0",
            );
            let _ = manager.shell(Some(&serial_owned), "settings put system user_rotation 0");
            let set = manager.shell(Some(&serial_owned), &format!("wm size {h}x{w}"));
            if !set.success {
                return Err(format!(
                    "wm size failed: {}",
                    set.error.unwrap_or_else(|| "unknown error".to_string())
                ));
            }
            Ok((h, w))
        })
        .await
        .map_err(|e| format!("spawn_blocking: {e}"))??;
        if self.get(serial).await.is_some() {
            log::info!(
                "[scrcpy_manager] rotate_device: restarting session for {serial:?} at {new_w}x{new_h}"
            );
            self.stop_for_restart(serial).await?;
            self.start(serial).await?;
        }
        Ok(())
    }

    /// Wake the device screen via KEYCODE_WAKEUP.
    ///
    /// # Errors
    ///
    /// Returns `Err` if the adb keyevent command fails.
    pub async fn screen_on(&self, serial: &str) -> Result<(), String> {
        log::debug!("[scrcpy_manager] screen_on: serial={serial:?}");
        // Use `adb shell input keyevent 224` (KEYCODE_WAKEUP) instead of scrcpy's
        // TYPE_SET_SCREEN_POWER_MODE, which doesn't work on headless emulators.
        let serial = serial.to_string();
        tokio::task::spawn_blocking(move || adb_shell_keyevent(&serial, 224))
            .await
            .map_err(|e| format!("spawn_blocking: {e}"))?
    }

    /// Put the device screen to sleep via KEYCODE_SLEEP.
    ///
    /// # Errors
    ///
    /// Returns `Err` if the adb keyevent command fails.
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
    ///
    /// # Errors
    ///
    /// Returns `Err` if no active scrcpy session exists for the serial.
    async fn get_session(&self, serial: &str) -> Result<Arc<ScrcpySession>, String> {
        self.session_or_starting(serial).await.ok_or_else(|| {
            log::warn!("[scrcpy_manager] no active scrcpy session for {serial:?}");
            format!("No active scrcpy session for {serial}")
        })
    }

    /// Resolve the session for `serial`, waiting while a `start` is in
    /// flight. A start shows up in `startup` before the session registers
    /// (`clear_startup` runs after the map insert), so the presence of a
    /// startup entry means the session will appear shortly — input commands
    /// arriving mid-start wait on `session_changes` instead of erroring out.
    /// Returns `None` when no session and no start exists (or the start
    /// finished/failed without registering).
    async fn session_or_starting(&self, serial: &str) -> Option<Arc<ScrcpySession>> {
        if let Some(session) = self.get(serial).await {
            return Some(session);
        }
        if !self.startup.lock().contains_key(serial) {
            return None;
        }
        log::debug!("[scrcpy_manager] {serial}: input arrived while session is starting — waiting");
        let deadline = std::time::Instant::now() + INJECT_SESSION_WAIT;
        loop {
            // Register interest BEFORE re-checking so a `notify_waiters()`
            // fired between the checks can't be missed.
            let notified = self.session_changes.notified();
            tokio::pin!(notified);
            notified.as_mut().enable();
            if let Some(session) = self.get(serial).await {
                return Some(session);
            }
            // Start finished (or failed) without registering → no session
            // is coming; stop waiting.
            if !self.startup.lock().contains_key(serial) {
                return None;
            }
            let remaining = deadline.saturating_duration_since(std::time::Instant::now());
            if remaining.is_zero() || tokio::time::timeout(remaining, notified).await.is_err() {
                return None;
            }
        }
    }

    /// Stop every active session. Called during application shutdown to close
    /// all ADB reverse tunnels and on-device scrcpy server processes. Returns
    /// once all sessions have been stopped (or errored, which is logged).
    pub async fn stop_all(&self) {
        log::trace!("[scrcpy_manager::ScrcpySessionManager::stop_all] entered");
        // Reject new sessions, then hold every per-serial lock so an in-flight
        // `start` finishes (or fails) before we drain — otherwise a session
        // could be registered after the drain and leak its device process.
        self.shutdown.store(true, Ordering::SeqCst);
        let locks: Vec<Arc<Mutex<()>>> = self.start_locks.lock().await.values().cloned().collect();
        let mut guards: Vec<tokio::sync::OwnedMutexGuard<()>> = Vec::with_capacity(locks.len());
        for lock in locks {
            guards.push(lock.lock_owned().await);
        }
        log::debug!(
            "[scrcpy_manager::ScrcpySessionManager::stop_all] holding {} per-serial lock(s)",
            guards.len()
        );
        let sessions: Vec<(String, Arc<ScrcpySession>)> =
            self.sessions.lock().await.drain().collect();
        self.statuses.lock().clear();
        self.startup.lock().clear();
        self.session_changes.notify_waiters();
        log::info!(
            "[scrcpy_manager::ScrcpySessionManager::stop_all] stopping {} session(s)",
            sessions.len()
        );
        for (serial, session) in sessions {
            if let Err(error) = session.stop().await {
                log::warn!(
                    "[scrcpy_manager::ScrcpySessionManager::stop_all] [{serial}] error during stop: {error}"
                );
            }
        }
    }
}

// --- ADB helper functions for device-level operations ---

/// Send a keyevent to the device via `adb shell input keyevent <keycode>`.
///
/// Uses ADB shell (not scrcpy control messages) because some scrcpy control
/// messages (TYPE_SET_SCREEN_POWER_MODE, TYPE_ROTATE_DEVICE) don't work on
/// headless emulators (`-no-window`).
/// # Errors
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

#[cfg(test)]
mod tests {
    use super::*;

    /// scrcpy v3.1 frame header: u64 pts_and_flags BE + u32 size BE.
    /// PACKET_FLAG_CONFIG = 1<<63, PACKET_FLAG_KEY_FRAME = 1<<62.
    #[test]
    fn parse_frame_header_plain_packet() {
        let pts: u64 = 0x0000_0001_2345_6789;
        let size: u32 = 1234;
        let mut buf = [0u8; 12];
        buf[0..8].copy_from_slice(&pts.to_be_bytes());
        buf[8..12].copy_from_slice(&size.to_be_bytes());
        let h = parse_frame_header(&buf);
        assert!(!h.config);
        assert!(!h.keyframe);
        assert_eq!(h.size, 1234);
    }

    #[test]
    fn parse_frame_header_config_packet() {
        let mut buf = [0u8; 12];
        buf[0..8].copy_from_slice(&PACKET_FLAG_CONFIG.to_be_bytes());
        buf[8..12].copy_from_slice(&56u32.to_be_bytes());
        let h = parse_frame_header(&buf);
        assert!(h.config);
        assert!(!h.keyframe);
        assert_eq!(h.size, 56);
    }

    #[test]
    fn parse_frame_header_keyframe_packet() {
        let mut buf = [0u8; 12];
        buf[0..8].copy_from_slice(&(0x42u64 | PACKET_FLAG_KEY_FRAME).to_be_bytes());
        buf[8..12].copy_from_slice(&4096u32.to_be_bytes());
        let h = parse_frame_header(&buf);
        assert!(!h.config);
        assert!(h.keyframe);
        assert_eq!(h.size, 4096);
    }

    /// Construct a session without touching ADB (video reader not spawned).
    fn test_session() -> ScrcpySession {
        let (video_tx, initial_rx) = broadcast::channel::<ScrcpyVideoPacket>(64);
        ScrcpySession {
            serial: "test".to_string(),
            socket_name: "scrcpy_00000000".to_string(),
            server_log_path: "/data/local/tmp/scrcpy_00000000.log".to_string(),
            video_width: AtomicU32::new(1920),
            video_height: AtomicU32::new(1080),
            scaled_width: AtomicU32::new(768),
            scaled_height: AtomicU32::new(432),
            video_tx,
            initial_video_rx: parking_lot::Mutex::new(Some(initial_rx)),
            last_config: Arc::new(parking_lot::Mutex::new(None)),
            control: Arc::new(Mutex::new(None)),
            cancel: tokio_util::sync::CancellationToken::new(),
        }
    }

    /// The first subscriber must receive packets sent before it subscribed
    /// (the reader starts before any frontend attaches), and must not get a
    /// separate cached config (it's already in the buffered stream).
    #[tokio::test]
    async fn subscribe_video_first_subscriber_gets_buffered_packets() {
        let session = test_session();
        let config = ScrcpyVideoPacket {
            data: bytes::Bytes::from_static(&[0, 0, 0, 1]),
        };
        let frame = ScrcpyVideoPacket {
            data: bytes::Bytes::from_static(&[1, 0, 0, 2]),
        };
        session.video_tx.send(config.clone()).unwrap();
        session.video_tx.send(frame.clone()).unwrap();

        let (mut rx, cached) = session.subscribe_video();
        assert!(cached.is_none(), "initial receiver carries its own config");
        assert_eq!(rx.recv().await.unwrap().data, config.data);
        assert_eq!(rx.recv().await.unwrap().data, frame.data);
    }

    /// A second subscriber gets a live receiver plus the cached config packet
    /// (and no packets sent before it subscribed).
    #[tokio::test]
    async fn subscribe_video_late_subscriber_gets_cached_config() {
        let session = test_session();
        session
            .video_tx
            .send(ScrcpyVideoPacket {
                data: bytes::Bytes::from_static(&[0]),
            })
            .unwrap();
        *session.last_config.lock() = Some(ScrcpyVideoPacket {
            data: bytes::Bytes::from_static(&[0, 9, 9]),
        });

        // First subscriber consumes the initial receiver.
        let (_rx1, cached1) = session.subscribe_video();
        assert!(cached1.is_none());

        // Second: live receiver + Some(last_config).
        let (mut rx2, cached2) = session.subscribe_video();
        assert_eq!(cached2.unwrap().data, vec![0, 9, 9]);
        // The pre-subscribe packet is not delivered to the live receiver.
        session
            .video_tx
            .send(ScrcpyVideoPacket {
                data: bytes::Bytes::from_static(&[1, 2, 3]),
            })
            .unwrap();
        assert_eq!(rx2.recv().await.unwrap().data, vec![1, 2, 3]);

        // last_config_packet exposes the cached config.
        assert_eq!(session.last_config_packet().unwrap().data, vec![0, 9, 9]);
    }

    /// scrcpy v3.1 codec meta: u32 codec id + u32 width + u32 height (BE),
    /// written by Streamer.writeVideoHeader when send_codec_meta=true.
    #[test]
    fn parse_codec_meta_reads_id_and_size() {
        let mut buf = [0u8; 12];
        buf[0..4].copy_from_slice(&0x68_36_34_5Fu32.to_be_bytes()); // 'h264' id
        buf[4..8].copy_from_slice(&768u32.to_be_bytes());
        buf[8..12].copy_from_slice(&432u32.to_be_bytes());
        let meta = parse_codec_meta(&buf);
        assert_eq!(meta.codec_id, 0x68_36_34_5F);
        assert_eq!(meta.width, 768);
        assert_eq!(meta.height, 432);
    }
}
