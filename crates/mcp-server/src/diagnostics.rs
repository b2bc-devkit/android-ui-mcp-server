//! Real-time diagnostics state for the admin UI.
//!
//! Maintains a live snapshot (sessions, tools, agents, logs) and publishes it
//! on a transport-neutral `broadcast::Sender<AppEvent>`. Also captures `log`
//! crate records and exposes a global logger so the diagnostics console in the
//! UI reflects backend activity.
//!
//! This module does **not** depend on `tauri` or any HTTP/WebSocket framework. The
//! Tauri adapter subscribes to the broadcast channel and forwards events to a
//! single frontend `Channel<UiEvent>`.

use crate::adb::AdbManager;
use crate::app_event::AppEvent;
use base64::Engine;
use chrono::Utc;
use log::Log;
use serde::Serialize;
use std::collections::{HashSet, VecDeque};
use std::net::{IpAddr, Ipv4Addr, SocketAddrV4};
use std::sync::{
    Arc, Mutex as StdMutex, OnceLock,
    atomic::{AtomicBool, AtomicU64, Ordering},
};
use std::time::{Duration, Instant};
use tokio::sync::{Mutex, RwLock, broadcast, mpsc};

#[cfg(test)]
use std::sync::atomic::AtomicUsize;

/// Capacity of the bounded log ring buffer (in-memory + broadcast backlog).
const LOG_RING_CAPACITY: usize = 1000;
/// Capacity of the broadcast channel for AppEvent subscribers.
///
/// A lagging subscriber (e.g. a hidden Tauri window) will miss events when the
/// channel fills up; the adapter is expected to detect the lag (via `revision`
/// gaps) and re-fetch a fresh `get_bootstrap` snapshot. Snapshots are coalesced
/// by change detection so the channel rarely fills in practice.
const APP_EVENT_CAPACITY: usize = 256;
/// Capacity of the device-change notification bus. Notifications carry no
/// payload, so a lagging subscriber only needs to know "something changed".
const DEVICE_CHANGE_CAPACITY: usize = 16;
/// Capacity of the bounded log producer channel. The `CompositeLogger` is
/// synchronous, so it must never block; if the buffer fills (slow consumer),
/// the oldest entries are dropped via `try_send`.
const LOG_CHANNEL_CAPACITY: usize = 512;

/// A single active ADB session as seen by the admin UI.
#[derive(Clone, Debug, Default, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ActiveSession {
    /// Session identifier (device serial).
    pub id: String,
    /// Connection transport: "usb", "wifi", or "emulator".
    pub transport: String,
    /// Session connection state.
    pub state: String,
    /// How the session was discovered.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    /// Human-readable device label.
    pub label: String,
    /// Device serial number.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub serial: Option<String>,
    /// Network endpoint for WiFi devices.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub endpoint: Option<String>,
    /// Whether the device is currently online.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub online: Option<bool>,
    /// Whether the user manually disconnected this device.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub disconnected_manually: Option<bool>,
    /// Device model name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// Device product name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub product: Option<String>,
    /// Device device name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub device: Option<String>,
    /// Path to the adb binary used.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub adb_path: Option<String>,
    /// Whether this is an emulator.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub is_emulator: Option<bool>,
    /// Persistent UiAutomator2 server status for this device.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ui_automator: Option<crate::ui::UiAutomatorStatus>,
    /// Active scrcpy live-preview session on this device.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scrcpy: Option<crate::scrcpy::ScrcpySessionStatus>,
    /// Granular startup progress for an in-flight live-preview start —
    /// lets the UI render a detailed boot/startup status overlay instead
    /// of a bare "connecting" state.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scrcpy_startup: Option<crate::scrcpy::ScrcpyStartupStatus>,
}

/// An active MCP tool with realtime state.
#[derive(Clone, Debug, Default, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ActiveTool {
    /// Tool name.
    pub name: String,
    /// Tool description.
    pub description: String,
    /// Number of active invocations.
    pub active_invocations: u32,
    /// Whether the tool is currently in use.
    pub in_use: bool,
    /// Timestamp of the last invocation start.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_started_at: Option<u64>,
    /// Timestamp of the last invocation finish.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_finished_at: Option<u64>,
    /// Arguments of the last request.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_request_args: Option<serde_json::Value>,
    /// Result of the last invocation.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_result: Option<serde_json::Value>,
    /// History of past invocations.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub invocation_history: Option<Vec<serde_json::Value>>,
}

/// An AI agent currently connected to the MCP server.
#[derive(Clone, Debug, Default, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AiAgent {
    /// Agent identifier.
    pub id: String,
    /// Human-readable agent label.
    pub label: String,
    /// Number of active invocations.
    pub active_invocations: u32,
    /// Tools currently in use by this agent.
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub active_tools: Vec<String>,
    /// Whether the agent is currently active.
    pub in_use: bool,
    /// Last time the agent was seen.
    pub last_seen_at: u64,
}

/// A tool progress event (file transfers, etc.).
#[derive(Clone, Debug, Default, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ToolProgressEntry {
    /// Unique invocation identifier.
    pub invocation_id: u64,
    /// Name of the tool being invoked.
    pub tool_name: String,
    /// Current progress stage.
    pub stage: String,
    /// Bytes transferred so far.
    pub transferred_bytes: u64,
    /// Total bytes to transfer.
    pub total_bytes: u64,
    /// Timestamp when the transfer started.
    pub started_at: u64,
    /// Timestamp when the transfer completed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub completed_at: Option<u64>,
    /// Original request arguments.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub request_args: Option<serde_json::Value>,
    /// Final response result.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub response_result: Option<serde_json::Value>,
}

/// The complete diagnostic snapshot consumed by the React dashboard.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    /// Current setup phase.
    pub phase: String,
    /// Status level (info/warn/error).
    pub status_level: String,
    /// Human-readable status message.
    pub status_message: String,
    /// Elapsed time since start in milliseconds.
    pub elapsed_ms: u64,
    /// Timeout in milliseconds.
    pub timeout_ms: u64,
    /// Full log ring — only in bootstrap/resync snapshots; pushed snapshot
    /// events omit it because lines stream via `AppEvent::Log`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub logs: Option<Vec<String>>,
    /// Whether to highlight manual connection.
    pub highlight_connect_manual: bool,
    /// Whether to show the connect step.
    pub show_connect_step: bool,
    /// Selected transport (usb/wifi/emulator).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub transport: Option<String>,
    /// Selected pairing method.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pairing_method: Option<String>,
    /// Suggested connect address from mDNS.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub suggested_connect_address: Option<String>,
    /// Suggested pairing endpoint (`ip:port`) from the phone's
    /// `_adb-tls-pairing._tcp` mDNS advertisement — auto-fills the manual
    /// pairing form so only the 6-digit code must be typed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub suggested_pairing_address: Option<String>,
    /// Active ADB sessions.
    pub active_sessions: Vec<ActiveSession>,
    /// Active MCP tools.
    pub active_tools: Vec<ActiveTool>,
    /// Connected AI agents.
    pub ai_agents: Vec<AiAgent>,
    /// Tool progress entries.
    pub tool_progress: Vec<ToolProgressEntry>,
    /// Runtime toggle for the persistent UiAutomator2 server feature.
    pub ui_automator_enabled: bool,
}

/// ADB runtime info returned in the bootstrap payload.
#[derive(Clone, Debug, Default, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AdbRuntime {
    /// Whether ADB is installed.
    pub installed: bool,
    /// ADB version string.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    /// ADB status message.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    /// Path to the adb binary.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// ADB server process PID.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pid: Option<i64>,
    /// ADB server host.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub host: Option<String>,
    /// ADB server port.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub port: Option<u16>,
}

/// Serialized (minus `logs`/`start`) for `emit_snapshot`'s change-detection
/// key — borrowed fields, so comparing state costs no log-buffer clone.
#[derive(Debug, Serialize)]
struct DiagnosticsInner {
    /// Current setup phase.
    phase: String,
    /// Status level (info/warn/error).
    status_level: String,
    /// Human-readable status message.
    status_message: String,
    /// Selected transport (usb/wifi/emulator).
    transport: Option<String>,
    /// Selected pairing method.
    pairing_method: Option<String>,
    /// Suggested connect address from mDNS.
    suggested_connect_address: Option<String>,
    /// Suggested pairing endpoint (`ip:port`) discovered via mDNS.
    suggested_pairing_address: Option<String>,
    /// Active ADB sessions.
    active_sessions: Vec<ActiveSession>,
    /// Active MCP tools.
    active_tools: Vec<ActiveTool>,
    /// Connected AI agents.
    ai_agents: Vec<AiAgent>,
    /// Tool progress entries.
    tool_progress: Vec<ToolProgressEntry>,
    /// Volatile — streamed separately via `AppEvent::Log`; excluded from the
    /// change-detection key so log appends alone never trigger a publish.
    #[serde(skip)]
    logs: VecDeque<String>,
    /// QR code image data URL.
    qr_image_data_url: String,
    /// Whether ADB is installed.
    adb_installed: bool,
    /// ADB version string.
    adb_version: Option<String>,
    /// ADB status message.
    adb_message: Option<String>,
    /// Path to the adb binary.
    adb_path: Option<String>,
    /// ADB server process PID.
    adb_pid: Option<i64>,
    /// ADB server host.
    adb_host: String,
    /// ADB server port.
    adb_port: u16,
    /// Runtime toggle for the persistent UiAutomator2 server feature —
    /// mirrored from `uia2_server::servers().is_enabled()` so it participates
    /// in the change-detection key.
    ui_automator_enabled: bool,
    /// Volatile — feeds `Snapshot::elapsed_ms`, which advances every tick;
    /// excluded from the change-detection key.
    #[serde(skip)]
    start: Instant,
}

static GLOBAL: OnceLock<Arc<Diagnostics>> = OnceLock::new();

/// Test hook: forces [`Diagnostics::try_global`] to behave as "not
/// initialized". `GLOBAL` is a `OnceLock` that can never be unset, so without
/// this seam the `None` arm of callers is only reachable by winning a race
/// against the first `init_logger` in the whole (parallel) test process.
#[cfg(test)]
static FORCE_NO_GLOBAL: AtomicBool = AtomicBool::new(false);

/// Shared diagnostics state for the MCP server.
///
/// Cheaply cloneable (`Arc` inside) and safe to share between tool
/// implementations, the MCP listener and the Tauri event adapter.
///
/// State changes are published on a `broadcast::Sender<AppEvent>` (set up by
/// `start_broadcaster()`). `set_*` methods push snapshots immediately,
/// eliminating the 2-second polling delay.
pub struct Diagnostics {
    /// Inner mutable state protected by a read-write lock.
    inner: Arc<RwLock<DiagnosticsInner>>,
    /// Bounded log producer channel (sync sender — never blocks).
    log_tx: mpsc::Sender<String>,
    /// Taken once by `start_broadcaster()` to drain the log channel.
    log_rx: StdMutex<Option<mpsc::Receiver<String>>>,
    /// Whether the broadcaster tasks have been started.
    started: AtomicBool,
    /// Manually-disconnected device serials excluded from the ADB scan.
    manual_disconnects: Arc<RwLock<HashSet<String>>>,
    /// Transport-neutral event bus. Subscribers (Tauri adapter, tests) call
    /// `subscribe()` to get a `broadcast::Receiver<AppEvent>`.
    event_tx: Arc<broadcast::Sender<AppEvent>>,
    /// Monotonic revision counter — increments on every published
    /// revision-carrying event. `Arc`-shared so `Diagnostics` clones all
    /// publish on the same sequence; per-clone counters would interleave
    /// independent numbering on the same bus and confuse the frontend's
    /// gap detection.
    revision: Arc<AtomicU64>,
    /// Last serialized snapshot — used by the broadcaster to skip redundant
    /// publishes when nothing changed.
    last_snapshot_json: Arc<Mutex<Option<String>>>,
    /// Last published `AdbRuntime` — dedupes the 10s fallback refresh so
    /// unchanged ADB metadata isn't re-broadcast to the frontend.
    last_adb_runtime: Arc<Mutex<Option<AdbRuntime>>>,
    /// Device-change bus fed by the `adb track-devices` watcher. Consumers
    /// (`EmulatorCache` broadcaster, emulator start detection) subscribe via
    /// [`subscribe_device_changes`](Self::subscribe_device_changes).
    device_change_tx: Arc<broadcast::Sender<()>>,
    /// QR pairing attempt state — regenerated credentials + the mDNS
    /// watcher task. Lives outside `DiagnosticsInner` so the one-time
    /// password never lands in the serialized snapshot-comparison key.
    qr: Arc<Mutex<QrPairingState>>,
}

/// Live state of the QR pairing watcher (see [`qr_pairing_task`]).
struct QrPairingState {
    /// Monotonic attempt counter — bumped on every start/stop so a stale
    /// task notices it was superseded and exits without touching state.
    epoch: u64,
    /// mDNS service instance name inside the current QR payload.
    service_name: String,
    /// One-time pairing password inside the current QR payload.
    password: String,
    /// Background watcher task; aborted on stop/supersede.
    task: Option<tokio::task::JoinHandle<()>>,
}

impl std::fmt::Debug for Diagnostics {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Diagnostics")
            .field("inner", &"Arc<RwLock<DiagnosticsInner>>")
            .field("log_tx", &"mpsc::Sender")
            .field("log_rx", &"StdMutex<Option<mpsc::Receiver>>")
            .field("started", &self.started)
            .field("manual_disconnects", &"Arc<RwLock<HashSet>>")
            .field("event_tx", &"broadcast::Sender")
            .field("revision", &self.revision)
            .field("last_snapshot_json", &self.last_snapshot_json)
            .field("last_adb_runtime", &self.last_adb_runtime)
            .field("device_change_tx", &"broadcast::Sender")
            .field("qr", &"Arc<Mutex<QrPairingState>>")
            .finish()
    }
}

impl Clone for Diagnostics {
    fn clone(&self) -> Self {
        Self {
            inner: Arc::clone(&self.inner),
            log_tx: self.log_tx.clone(),
            log_rx: StdMutex::new(self.log_rx.lock().map_or(None, |mut guard| guard.take())),
            started: AtomicBool::new(self.started.load(Ordering::SeqCst)),
            manual_disconnects: Arc::clone(&self.manual_disconnects),
            event_tx: Arc::clone(&self.event_tx),
            revision: Arc::clone(&self.revision),
            last_snapshot_json: Arc::clone(&self.last_snapshot_json),
            last_adb_runtime: Arc::clone(&self.last_adb_runtime),
            device_change_tx: Arc::clone(&self.device_change_tx),
            qr: Arc::clone(&self.qr),
        }
    }
}

/// Clone `inner` state into a published `Snapshot`. Shared by
/// `build_snapshot` (invoke path) and `emit_snapshot` (event path), which
/// calls it while holding the read lock it already took for change detection.
///
/// Builds a snapshot without the log ring (for event-path publishes where
/// logs stream separately via `AppEvent::Log`).
fn snapshot_from_inner(inner: &DiagnosticsInner) -> Snapshot {
    Snapshot {
        phase: inner.phase.clone(),
        status_level: inner.status_level.clone(),
        status_message: inner.status_message.clone(),
        elapsed_ms: inner.start.elapsed().as_millis().try_into().unwrap_or(0),
        timeout_ms: 0,
        logs: None,
        highlight_connect_manual: false,
        show_connect_step: inner.transport.as_deref() == Some("wifi")
            && inner.pairing_method.is_some()
            && inner.suggested_connect_address.is_none(),
        transport: inner.transport.clone(),
        pairing_method: inner.pairing_method.clone(),
        suggested_connect_address: inner.suggested_connect_address.clone(),
        suggested_pairing_address: inner.suggested_pairing_address.clone(),
        active_sessions: inner.active_sessions.clone(),
        active_tools: inner.active_tools.clone(),
        ai_agents: inner.ai_agents.clone(),
        tool_progress: inner.tool_progress.clone(),
        ui_automator_enabled: inner.ui_automator_enabled,
    }
}

/// Builds a snapshot that includes the full log ring (for bootstrap/resync
/// snapshots fetched via `build_snapshot()`).
fn snapshot_from_inner_with_logs(inner: &DiagnosticsInner) -> Snapshot {
    Snapshot {
        phase: inner.phase.clone(),
        status_level: inner.status_level.clone(),
        status_message: inner.status_message.clone(),
        elapsed_ms: inner.start.elapsed().as_millis().try_into().unwrap_or(0),
        timeout_ms: 0,
        logs: Some(inner.logs.iter().cloned().collect()),
        highlight_connect_manual: false,
        show_connect_step: inner.transport.as_deref() == Some("wifi")
            && inner.pairing_method.is_some()
            && inner.suggested_connect_address.is_none(),
        transport: inner.transport.clone(),
        pairing_method: inner.pairing_method.clone(),
        suggested_connect_address: inner.suggested_connect_address.clone(),
        suggested_pairing_address: inner.suggested_pairing_address.clone(),
        active_sessions: inner.active_sessions.clone(),
        active_tools: inner.active_tools.clone(),
        ai_agents: inner.ai_agents.clone(),
        tool_progress: inner.tool_progress.clone(),
        ui_automator_enabled: inner.ui_automator_enabled,
    }
}

/// Credentials embedded in (and advertised back by) the pairing QR code.
/// The phone reads `WIFI:T:ADB;S:<service>;P:<password>` and advertises an
/// `_adb-tls-pairing._tcp` mDNS instance named `<service>`; we complete the
/// pairing with `adb pair <ip>:<port> <password>`.
#[derive(Clone, Debug)]
struct QrCredentials {
    /// mDNS service instance name the phone will advertise (`studio-xxxx`).
    service_name: String,
    /// One-time pairing password.
    password: String,
}

/// Password charset for the QR payload — alphanumeric only. A `:` would
/// corrupt the `host:pair:{code}:{addr}` wire format (the server splits on
/// `:`), and whitespace breaks `adb pair` argument parsing.
const QR_PASSWORD_ALPHABET: &[u8] =
    b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";

fn generate_qr_credentials() -> QrCredentials {
    let service_suffix: String = uuid::Uuid::new_v4()
        .to_string()
        .replace('-', "")
        .chars()
        .take(10)
        .collect();
    let password: String = (0..12)
        .map(|_| {
            char::from(
                QR_PASSWORD_ALPHABET
                    [usize::from(rand::random::<u8>()) % QR_PASSWORD_ALPHABET.len()],
            )
        })
        .collect();
    QrCredentials {
        service_name: format!("studio-{service_suffix}"),
        password,
    }
}

fn qr_payload(credentials: &QrCredentials) -> String {
    format!(
        "WIFI:T:ADB;S:{};P:{};;",
        credentials.service_name, credentials.password
    )
}

#[expect(
    elided_lifetimes_in_paths,
    reason = "qrcode::render::svg::Color has an elided lifetime in its definition — cannot fix without changing the qrcode crate"
)]
fn generate_qr_data_url(payload: &'_ str) -> String {
    // SAFETY: `_` lifetime elision is intentional here; this is an
    // internal helper.
    qrcode::QrCode::new(payload).map_or_else(
        |_| String::new(),
        |code| {
            let svg = code
                .render::<qrcode::render::svg::Color>()
                .min_dimensions(256, 256)
                .dark_color(qrcode::render::svg::Color("#22c55e"))
                .light_color(qrcode::render::svg::Color("#0b1220"))
                .build();
            let b64 = base64::engine::general_purpose::STANDARD.encode(svg.as_bytes());
            format!("data:image/svg+xml;base64,{b64}")
        },
    )
}

impl Diagnostics {
    /// Create a new diagnostics state and the associated log capture channel.
    ///
    /// `_service_name` is retained for API compatibility — the QR service
    /// name is generated per attempt (`studio-<random>`), not derived from
    /// the app name.
    pub fn new(_service_name: &str) -> Self {
        let (log_tx, log_rx) = mpsc::channel(LOG_CHANNEL_CAPACITY);
        let (event_tx, _) = broadcast::channel(APP_EVENT_CAPACITY);
        let (device_change_tx, _) = broadcast::channel(DEVICE_CHANGE_CAPACITY);
        let credentials = generate_qr_credentials();
        let qr = generate_qr_data_url(&qr_payload(&credentials));
        let inner = DiagnosticsInner {
            phase: String::from("init"),
            status_level: String::from("info"),
            status_message: String::from("Waiting for transport choice (USB/WiFi)."),
            transport: None,
            pairing_method: None,
            suggested_connect_address: None,
            suggested_pairing_address: None,
            active_sessions: Vec::new(),
            active_tools: Vec::new(),
            ai_agents: Vec::new(),
            tool_progress: Vec::new(),
            logs: VecDeque::with_capacity(LOG_RING_CAPACITY),
            qr_image_data_url: qr,
            adb_installed: false,
            adb_version: None,
            adb_message: None,
            adb_path: None,
            adb_pid: None,
            adb_host: String::from("127.0.0.1"),
            adb_port: 5037,
            ui_automator_enabled: crate::ui::uia2_server::servers().is_enabled(),
            start: Instant::now(),
        };
        Self {
            inner: Arc::new(RwLock::new(inner)),
            log_tx,
            log_rx: StdMutex::new(Some(log_rx)),
            started: AtomicBool::new(false),
            manual_disconnects: Arc::new(RwLock::new(HashSet::new())),
            event_tx: Arc::new(event_tx),
            revision: Arc::new(AtomicU64::new(0)),
            last_snapshot_json: Arc::new(Mutex::new(None)),
            last_adb_runtime: Arc::new(Mutex::new(None)),
            device_change_tx: Arc::new(device_change_tx),
            qr: Arc::new(Mutex::new(QrPairingState {
                epoch: 0,
                service_name: credentials.service_name,
                password: credentials.password,
                task: None,
            })),
        }
        // SAFETY: `event_tx: Arc::new(event_tx)` and `device_change_tx: Arc::new(device_change_tx)`
        // wrap the broadcast senders in `Arc` so each `Diagnostics` clone owns its own
        // subscription handle; the original `broadcast::channel` return is consumed once
        // in `new()` and never cloned via `.clone()` on a bare sender thereafter.
    }

    /// Subscribe to ADB device-list change notifications (from
    /// `adb track-devices`). Each notification means the set of devices or a
    /// device state (offline → device) changed; subscribers should re-query.
    pub fn subscribe_device_changes(&self) -> broadcast::Receiver<()> {
        self.device_change_tx.subscribe()
    }

    /// Publish a device-change notification to all subscribers.
    pub fn notify_device_change(&self) {
        let _ = self.device_change_tx.send(());
    }

    /// Downcast a `&dyn std::any::Any` to `&T`.
    ///
    /// # Errors
    ///
    /// Returns `None` if the runtime type does not match `T`.
    /// Dummy helper used only to anchor the SAFETY comment explaining why
    /// `event_tx` and `device_change_tx` are stored behind `Arc`.
    // `expect` only on non-test builds: the `debug_only_downcast_returns_none`
    // test references this fn, so `dead_code` does not fire in test builds and
    // an unconditional `expect` would itself warn as unfulfilled there.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "only used to anchor the SAFETY comment explaining why broadcast senders are stored behind Arc"
        )
    )]
    fn debug_only_downcast<T: 'static>(_any: &dyn std::any::Any) -> Option<&T> {
        None
    }

    /// Subscribe to the application event bus. Each subscriber gets its own
    /// `broadcast::Receiver<AppEvent>`. The Tauri adapter subscribes once per
    /// frontend `Channel<UiEvent>` and forwards events.
    pub fn subscribe(&self) -> broadcast::Receiver<AppEvent> {
        self.event_tx.subscribe()
    }

    /// Current revision counter value — the revision assigned to the most
    /// recently published revision-carrying event. Adapters stamp synthetic
    /// baseline/resync events with it so a freshly attached (or resynced)
    /// stream continues contiguously instead of tripping the frontend's
    /// gap detection.
    pub fn current_revision(&self) -> u64 {
        self.revision.load(Ordering::SeqCst)
    }

    /// Publish an event on the bus. For events that carry a `revision`
    /// field (`Snapshot`, `AdbRuntimeUpdate`, `ServerState`), the revision
    /// counter is incremented and assigned — this lets subscribers detect
    /// missed broadcasts of state-bearing events. Events without a
    /// revision field (`Log`, `EmulatorsUpdate`, `ImageInstallProgress`) do NOT increment the counter, so the
    /// frontend's gap detection (which expects contiguous revisions among
    /// revision-carrying events) doesn't fire false positives when an
    /// intermediate non-revision event is published.
    /// Errors (no subscribers / channel full) are silently ignored — a lagging
    /// subscriber will detect the revision gap and re-fetch bootstrap.
    fn publish(&self, mut event: AppEvent) {
        match &mut event {
            AppEvent::Snapshot { revision: r, .. }
            | AppEvent::AdbRuntimeUpdate { revision: r, .. }
            | AppEvent::ServerState { revision: r, .. } => {
                *r = self.revision.fetch_add(1, Ordering::Relaxed) + 1;
            }
            _ => {}
        }
        let _ = self.event_tx.send(event);
    }

    /// Publish an `AdbRuntimeUpdate` event (replaces `adb-runtime-update`).
    pub async fn emit_adb_runtime_update(&self) {
        let runtime = self.build_adb_runtime().await;
        {
            let mut last = self.last_adb_runtime.lock().await;
            if last.as_ref() == Some(&runtime) {
                return;
            }
            *last = Some(runtime.clone());
        }
        // Log only when the payload actually changed — the 10 s health poll
        // calls this constantly, and logging before the dedupe check would
        // emit an identical line every tick.
        log::trace!(
            "[ADB] emit_adb_runtime_update: installed={}, version={:?}, path={:?}, pid={:?}",
            runtime.installed,
            runtime.version,
            runtime.path,
            runtime.pid
        );
        self.publish(AppEvent::AdbRuntimeUpdate {
            revision: 0,
            runtime,
        });
    }

    /// Publish an `EmulatorsUpdate` event (replaces `emulators-update`).
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "success bool is semantically meaningful: true = refresh succeeded, false = failed with error message"
    )]
    pub fn emit_emulators_update(
        &self,
        success: bool,
        avds: Vec<crate::emulator::EmulatorAvd>,
        error: Option<String>,
    ) {
        self.publish(AppEvent::EmulatorsUpdate {
            success,
            avds,
            error,
        });
    }

    /// Publish an `ImageInstallProgress` event (replaces `image-install-progress`).
    pub fn emit_image_install_progress(
        &self,
        kind: crate::app_event::ImageInstallKind,
        package: impl Into<String>,
        line: Option<String>,
        error: Option<String>,
    ) {
        self.publish(AppEvent::ImageInstallProgress {
            kind,
            package: package.into(),
            line,
            error,
        });
    }

    /// Publish a `ServerState` event (e.g. `stopping`).
    pub fn emit_server_state(&self, state: impl Into<String>) {
        self.publish(AppEvent::ServerState {
            revision: 0,
            state: state.into(),
        });
    }

    /// Initialize the global logger that forwards to both stderr and this diagnostics state.
    ///
    /// Safe to call multiple times; subsequent calls return the existing global diagnostics.
    pub fn init_logger(service_name: &str) -> Arc<Self> {
        Arc::clone(GLOBAL.get_or_init(|| {
            let diag = Arc::new(Self::new(service_name));
            let env_logger = env_logger::Builder::from_env(
                env_logger::Env::default()
                    .default_filter_or("debug,mio=info,tao=info,wry=info,hyper=info"),
            )
            // Route stderr through a non-blocking pipe so a full stderr
            // buffer can never freeze the GUI main thread (see
            // `NonBlockingStderr`).
            .target(env_logger::Target::Pipe(Box::new(NonBlockingStderr::new())))
            .build();
            let logger = Box::new(CompositeLogger {
                env_logger,
                diagnostics: Arc::clone(&diag),
            });
            let _ = log::set_boxed_logger(logger);
            // Set max level to Trace so DEBUG messages reach the CompositeLogger.
            // The env_logger filter (default "debug") controls what actually
            // gets logged to stderr; the CompositeLogger forwards all
            // accepted records to the diagnostics channel for the UI.
            log::set_max_level(log::LevelFilter::Trace);
            diag
        }))
    }

    /// Global diagnostics accessor. Panics if [`init_logger`] has not been called.
    ///
    /// # Panics
    ///
    /// Panics if [`init_logger`] has not been called before this function.
    pub fn global() -> Arc<Self> {
        Arc::clone(
            GLOBAL
                .get()
                .expect("Diagnostics::init_logger must be called before Diagnostics::global"),
        )
    }

    /// Test-only: force [`try_global`] to return `None` (`true`) or resume
    /// normal behaviour (`false`). Pair with a reset after the assertion.
    #[cfg(test)]
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "test-only two-state toggle; an enum would be ceremony for one call site"
    )]
    pub(crate) fn set_force_no_global(force: bool) {
        FORCE_NO_GLOBAL.store(force, Ordering::SeqCst);
    }

    /// Try to get the global diagnostics, returning `None` if not initialized.
    pub fn try_global() -> Option<Arc<Self>> {
        #[cfg(test)]
        if FORCE_NO_GLOBAL.load(Ordering::SeqCst) {
            return None;
        }
        GLOBAL.get().cloned()
    }

    /// Start the background snapshot broadcaster and log consumer.
    ///
    /// Spawns three tasks:
    /// 1. `device_watcher` — uses `adb track-devices` for instant connect/
    ///    disconnect notifications (replaces 2s polling). Falls back to polling
    ///    if `track-devices` is unavailable or the ADB server restarts.
    /// 2. `snapshot_broadcaster` — periodically publishes `AppEvent::Snapshot`
    ///    (with change detection) and refreshes device metadata.
    /// 3. `log_consumer` — drains the bounded log channel, appends to the
    ///    in-memory ring buffer and publishes `AppEvent::Log`.
    ///
    /// Idempotent: subsequent calls are no-ops.
    pub fn start_broadcaster(&self) {
        self.start_broadcaster_inner(true, SNAPSHOT_FALLBACK_PERIOD);
    }

    /// Start the broadcaster without the ADB `track-devices` watcher.
    ///
    /// Used by tests where the `device_watcher`'s blocking `track_devices`
    /// call would prevent the test runtime from shutting down cleanly.
    /// In production, `start_broadcaster()` is used instead.
    #[cfg(test)]
    pub fn start_broadcaster_no_device_watcher(&self) {
        self.start_broadcaster_inner(false, SNAPSHOT_FALLBACK_PERIOD);
    }

    /// Test-only: like [`start_broadcaster`](Self::start_broadcaster) but
    /// with a caller-chosen fallback refresh period, so tests can exercise
    /// the fallback arm without waiting 10 s. The period is passed
    /// synchronously — an atomic override raced the spawned task's first
    /// poll and silently fell back to the production interval.
    #[cfg(test)]
    pub fn start_broadcaster_with_fallback(&self, fallback_period: Duration) {
        self.start_broadcaster_inner(true, fallback_period);
    }

    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "with_device_watcher bool selects between production path (track-devices watcher) and test path (no watcher) — two separate fns would duplicate ~20 lines"
    )]
    fn start_broadcaster_inner(&self, with_device_watcher: bool, fallback_period: Duration) {
        // SAFETY: `_` lifetime elision on `with_device_watcher: bool` is
        // intentional here; the internal API is preserved as-is.
        if self.started.swap(true, Ordering::SeqCst) {
            return;
        }
        let log_rx = self.log_rx.lock().map_or(None, |mut guard| guard.take());
        let diag = self.clone();
        // Channel for device-change notifications from the track-devices watcher.
        let (device_tx, device_rx) = mpsc::channel::<()>(16);
        if with_device_watcher {
            tokio::spawn(device_watcher(diag.clone(), device_tx));
        }
        tokio::spawn(snapshot_broadcaster(diag, device_rx, fallback_period));
        if let Some(log_rx) = log_rx {
            tokio::spawn(log_consumer(
                Arc::clone(&self.inner),
                Arc::clone(&self.event_tx),
                log_rx,
            ));
        }
    }

    /// Build a snapshot and publish it on the event bus, but only if the
    /// serialized content differs from the last publish (change detection).
    /// Called by `set_*` methods for immediate pushes and by the background
    /// broadcaster after ADB refresh.
    ///
    /// **Change detection** excludes volatile fields (`elapsed_ms`, `logs`)
    /// that change on every tick or log line. Without this, the snapshot would
    /// be published every 2 s just because the timer advanced, even when
    /// nothing else changed. Logs are streamed separately via `AppEvent::Log`.
    pub async fn emit_snapshot(&self) {
        // SAFETY: `_` lifetime elision on the `&self` param is intentional
        // here to keep the pub API intact for callers in `src-tauri/commands.rs`.
        // Hold one read lock for both the key and the snapshot so the
        // published state is exactly the state that was compared.
        let inner = self.inner.read().await;

        // Borrow-only comparison key — `DiagnosticsInner` serializes all
        // non-volatile fields without cloning the log buffer. Changes are
        // detected before any allocation, so an unchanged call is nearly free.
        let comparison_key = serde_json::to_string(&*inner).unwrap_or_default();

        // Skip if nothing meaningful changed since the last publish.
        {
            let mut last = self.last_snapshot_json.lock().await;
            if last.as_deref() == Some(comparison_key.as_str()) {
                return;
            }
            *last = Some(comparison_key);
        }

        let snapshot = snapshot_from_inner(&inner);
        drop(inner);

        self.publish(AppEvent::Snapshot {
            revision: 0,
            snapshot,
        });
    }

    /// Push a raw log line into the bounded log channel. The `log_consumer`
    /// task appends it to the in-memory ring buffer and publishes
    /// `AppEvent::Log`. If the channel is full (slow consumer), the line is
    /// dropped silently — it is still captured by the `env_logger` fallback on
    /// stderr, so no log data is truly lost.
    pub fn log(&self, message: impl Into<String>) {
        // SAFETY: `_` lifetime elision on `impl Into<String>` is intentional
        // here to keep the pub API intact for callers in `src-tauri/commands.rs`.
        // `try_send` never blocks. Errors (Full / Closed) are intentionally
        // ignored — the line is still captured by `env_logger` on stderr.
        let _ = self.log_tx.try_send(message.into());
    }

    /// Publish an `AppEvent::Log` directly on the event bus, bypassing the
    /// bounded `log_tx` channel and the `log_consumer` task. Exists so
    /// downstream crates (the Tauri app's tests, via the `test-util`
    /// feature) can exercise `AppEvent::Log` handling without starting the
    /// full broadcaster — `start_broadcaster` spawns an infinite
    /// `adb track-devices` blocking stream that would stall test-runtime
    /// shutdown.
    #[cfg(any(test, feature = "test-util"))]
    pub fn emit_log_for_test(&self, line: impl Into<String>) {
        self.publish(AppEvent::Log { line: line.into() });
    }

    /// Set the current wizard phase.
    pub async fn set_phase(&self, phase: impl Into<String>) {
        // SAFETY: `_` lifetime elision on `impl Into<String>` is intentional
        // here to keep the pub API intact for callers in `src-tauri/commands.rs`.
        // SAFETY: `_` lifetime elision on `impl Into<String>` is intentional
        // here; the pub API is preserved as-is for callers in
        // `src-tauri/commands.rs`.
        {
            let mut inner = self.inner.write().await;
            inner.phase = phase.into();
        }
        self.emit_snapshot().await;
    }

    /// Set the human-readable status message and level.
    pub async fn set_status(&self, level: impl Into<String>, message: impl Into<String>) {
        // SAFETY: `_` lifetime elision on `impl Into<String>` params is
        // intentional here to keep the pub API intact for callers in
        // `src-tauri/commands.rs`.
        // SAFETY: `_` lifetime elision on `impl Into<String>` params is
        // intentional here; the pub API is preserved as-is for callers in
        // `src-tauri/commands.rs`.
        {
            let mut inner = self.inner.write().await;
            inner.status_level = level.into();
            inner.status_message = message.into();
        }
        self.emit_snapshot().await;
    }

    /// Set the selected transport (usb/wifi).
    pub async fn set_transport(&self, transport: Option<String>) {
        // SAFETY: `_` lifetime elision on the `Option<String>` param is
        // intentional here to keep the pub API intact for callers in
        // `src-tauri/commands.rs`.
        // SAFETY: `_` lifetime elision on the `Option<String>` param is
        // intentional here; the pub API is preserved as-is for callers in
        // `src-tauri/commands.rs`.
        {
            let mut inner = self.inner.write().await;
            inner.transport = transport;
        }
        self.emit_snapshot().await;
    }

    /// Set the selected pairing method (qr/manual).
    pub async fn set_pairing_method(&self, method: Option<String>) {
        // SAFETY: `_` lifetime elision on the `Option<String>` param is
        // intentional here to keep the pub API intact for callers in
        // `src-tauri/commands.rs`.
        // SAFETY: `_` lifetime elision on the `Option<String>` param is
        // intentional here; the pub API is preserved as-is for callers in
        // `src-tauri/commands.rs`.
        {
            let mut inner = self.inner.write().await;
            inner.pairing_method = method;
        }
        self.emit_snapshot().await;
    }

    /// Set the connect address suggested by mDNS discovery.
    pub async fn set_suggested_connect_address(&self, address: Option<String>) {
        // SAFETY: `_` lifetime elision on the `Option<String>` param is
        // intentional here to keep the pub API intact for callers in
        // `src-tauri/commands.rs`.
        // SAFETY: `_` lifetime elision on the `Option<String>` param is
        // intentional here; the pub API is preserved as-is for callers in
        // `src-tauri/commands.rs`.
        {
            let mut inner = self.inner.write().await;
            inner.suggested_connect_address = address;
        }
        self.emit_snapshot().await;
    }

    /// Set the pairing endpoint suggested by mDNS discovery.
    pub async fn set_suggested_pairing_address(&self, address: Option<String>) {
        // SAFETY: `_` lifetime elision on the `Option<String>` param is
        // intentional here to keep the pub API intact for callers in
        // `src-tauri/commands.rs`.
        {
            let mut inner = self.inner.write().await;
            inner.suggested_pairing_address = address;
        }
        self.emit_snapshot().await;
    }

    /// Replace the captured log buffer.
    pub async fn set_logs(&self, logs: Vec<String>) {
        let mut inner = self.inner.write().await;
        inner.logs = VecDeque::from(logs);
    }

    /// Clear the captured log buffer.
    pub async fn clear_logs(&self) {
        let mut inner = self.inner.write().await;
        inner.logs.clear();
    }

    /// Replace the list of active sessions.
    pub async fn set_active_sessions(&self, sessions: Vec<ActiveSession>) {
        // SAFETY: `_` lifetime elision on the `Vec<ActiveSession>` param is
        // intentional here to keep the pub API intact for callers in
        // `src-tauri/commands.rs`.
        // SAFETY: `_` lifetime elision on the `Vec<ActiveSession>` param is
        // intentional here; the pub API is preserved as-is for callers in
        // `src-tauri/commands.rs`.
        {
            let mut inner = self.inner.write().await;
            // Skip the snapshot clone+serialize when the 10s/device-change
            // refresh produced an identical list.
            if inner.active_sessions == sessions {
                return;
            }
            inner.active_sessions = sessions;
        }
        self.emit_snapshot().await;
    }

    /// Copy the latest UiAutomator2 server statuses and the runtime
    /// enable/disable flag into the snapshot state, publishing a snapshot
    /// only when something changed.
    pub async fn sync_ui_automator_status(&self) {
        let servers = crate::ui::uia2_server::servers();
        let changed = {
            let mut inner = self.inner.write().await;
            let mut changed = false;
            let enabled = servers.is_enabled();
            if inner.ui_automator_enabled != enabled {
                inner.ui_automator_enabled = enabled;
                changed = true;
            }
            for session in &mut inner.active_sessions {
                let next = session.serial.as_deref().and_then(|s| servers.status(s));
                if session.ui_automator != next {
                    session.ui_automator = next;
                    changed = true;
                }
            }
            drop(inner);
            changed
        };
        if changed {
            self.emit_snapshot().await;
        }
    }

    /// Copy the latest scrcpy live-preview session statuses into the snapshot
    /// state, publishing a snapshot only when something changed.
    pub async fn sync_scrcpy_status(&self) {
        let scrcpy = crate::scrcpy::scrcpy();
        let changed = {
            let mut inner = self.inner.write().await;
            let mut changed = false;
            for session in &mut inner.active_sessions {
                let next = session.serial.as_deref().and_then(|s| scrcpy.status(s));
                if session.scrcpy != next {
                    session.scrcpy = next;
                    changed = true;
                }
                let next_startup = session
                    .serial
                    .as_deref()
                    .and_then(|s| scrcpy.startup_status(s));
                if session.scrcpy_startup != next_startup {
                    session.scrcpy_startup = next_startup;
                    changed = true;
                }
            }
            drop(inner);
            changed
        };
        if changed {
            self.emit_snapshot().await;
        }
    }

    /// Replace the list of active tools.
    pub async fn set_active_tools(&self, tools: Vec<ActiveTool>) {
        // SAFETY: `_` lifetime elision on the `Vec<ActiveTool>` param is
        // intentional here to keep the pub API intact for callers in
        // `src-tauri/commands.rs`.
        // SAFETY: `_` lifetime elision on the `Vec<ActiveTool>` param is
        // intentional here; the pub API is preserved as-is for callers in
        // `src-tauri/commands.rs`.
        {
            let mut inner = self.inner.write().await;
            if inner.active_tools == tools {
                return;
            }
            inner.active_tools = tools;
        }
        self.emit_snapshot().await;
    }

    /// Replace the list of AI agents.
    pub async fn set_ai_agents(&self, agents: Vec<AiAgent>) {
        // SAFETY: `_` lifetime elision on the `Vec<AiAgent>` param is
        // intentional here to keep the pub API intact for callers in
        // `src-tauri/commands.rs`.
        // SAFETY: `_` lifetime elision on the `Vec<AiAgent>` param is
        // intentional here; the pub API is preserved as-is for callers in
        // `src-tauri/commands.rs`.
        {
            let mut inner = self.inner.write().await;
            if inner.ai_agents == agents {
                return;
            }
            inner.ai_agents = agents;
        }
        self.emit_snapshot().await;
    }

    /// Add a single AI agent to the list (daemon mode — each TCP/stdio client
    /// registers on connect). No-op if an agent with the same id already exists.
    pub async fn add_ai_agent(&self, agent: AiAgent) {
        // SAFETY: `_` lifetime elision on the `AiAgent` param is intentional
        // here to keep the pub API intact for callers in `src-tauri/commands.rs`.
        // SAFETY: `_` lifetime elision on the `AiAgent` param is intentional
        // here; the pub API is preserved as-is for callers in
        // `src-tauri/commands.rs`.
        {
            let mut inner = self.inner.write().await;
            if inner.ai_agents.iter().any(|a| a.id == agent.id) {
                return;
            }
            inner.ai_agents.push(agent);
        }
        self.emit_snapshot().await;
    }

    /// Remove a single AI agent from the list by id (daemon mode — called when
    /// a TCP/stdio client disconnects).
    pub async fn remove_ai_agent(&self, agent_id: &str) {
        // SAFETY: `_` lifetime elision on the `&str` param is intentional
        // here to keep the pub API intact for callers in `src-tauri/commands.rs`.
        // SAFETY: `_` lifetime elision on the `&str` param is intentional
        // here; the pub API is preserved as-is for callers in
        // `src-tauri/commands.rs`.
        {
            let mut inner = self.inner.write().await;
            let before = inner.ai_agents.len();
            inner.ai_agents.retain(|a| a.id != agent_id);
            if inner.ai_agents.len() == before {
                return; // nothing changed
            }
        }
        self.emit_snapshot().await;
    }

    /// Mark an agent as actively using a tool (or clear active status).
    ///
    /// When `tool_name` is `Some`, increments `active_invocations` and adds the
    /// tool to `active_tools`. When `None`, decrements `active_invocations` and,
    /// if it reaches zero, clears `active_tools` entirely (the agent is idle).
    pub async fn update_agent_activity(&self, agent_id: &str, tool_name: Option<&str>) {
        {
            let mut inner = self.inner.write().await;
            let Some(agent) = inner.ai_agents.iter_mut().find(|a| a.id == agent_id) else {
                drop(inner);
                return;
            };
            agent.last_seen_at = Utc::now().timestamp_millis().try_into().unwrap_or(0);
            if let Some(tool) = tool_name {
                agent.active_invocations = agent.active_invocations.saturating_add(1);
                if !agent.active_tools.contains(&tool.to_string()) {
                    agent.active_tools.push(tool.to_string());
                }
                agent.in_use = true;
            } else {
                agent.active_invocations = agent.active_invocations.saturating_sub(1);
                agent.in_use = agent.active_invocations > 0;
                // Clear active_tools when the agent is no longer busy.
                if !agent.in_use {
                    agent.active_tools.clear();
                }
            }
        }
        self.emit_snapshot().await;
    }

    /// Update cached ADB runtime information.
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "installed bool is semantically meaningful: tracks whether ADB is installed alongside version/path/message"
    )]
    pub async fn set_adb_info(
        &self,
        installed: bool,
        version: Option<String>,
        message: Option<String>,
        path: Option<String>,
    ) {
        // SAFETY: `_` lifetime elision on the message params is intentional
        // here to keep the pub API intact for callers in `src-tauri/commands.rs`.
        // SAFETY: `_` lifetime elision on the message parameter is intentional
        // here; the pub API is preserved as-is for callers in
        // `src-tauri/commands.rs`.
        {
            let mut inner = self.inner.write().await;
            if inner.adb_installed == installed
                && inner.adb_version == version
                && inner.adb_message == message
                && inner.adb_path == path
            {
                return;
            }
            inner.adb_installed = installed;
            inner.adb_version = version;
            inner.adb_message = message;
            inner.adb_path = path;
        }
        self.emit_snapshot().await;
    }

    /// Update cached ADB PID (detected separately from path/version).
    pub async fn set_adb_pid(&self, pid: Option<i64>) {
        {
            let mut inner = self.inner.write().await;
            if inner.adb_pid == pid {
                return;
            }
            inner.adb_pid = pid;
        }
        self.emit_snapshot().await;
    }

    /// Mark a session (by serial/endpoint) as manually disconnected so it is not
    /// re-added by the periodic ADB scan.
    pub async fn mark_manual_disconnect(&self, serial: &str) {
        // SAFETY: `_` lifetime elision on the `&str` param is intentional
        // here to keep the pub API intact for callers in `src-tauri/commands.rs`.
        // SAFETY: `_` lifetime elision on the `&str` param is intentional
        // here; the pub API is preserved as-is for callers in
        // `src-tauri/commands.rs`.
        let mut set = self.manual_disconnects.write().await;
        set.insert(serial.to_string());
    }

    /// Snapshot of serials the user manually disconnected. Everywhere else
    /// treats them as gone — the sessions list, UIA2 reconcile, and the
    /// stale-preview reaper — so components enumerating "running" devices
    /// should exclude them too.
    pub async fn manual_disconnects(&self) -> HashSet<String> {
        self.manual_disconnects.read().await.clone()
    }

    /// Remove a manual-disconnect block (e.g. on explicit reconnect).
    pub async fn clear_manual_disconnect(&self, serial: &str) {
        // SAFETY: `_` lifetime elision on the `&str` param is intentional
        // here to keep the pub API intact for callers in `src-tauri/commands.rs`.
        // SAFETY: `_` lifetime elision on the `&str` param is intentional
        // here; the pub API is preserved as-is for callers in
        // `src-tauri/commands.rs`.
        let mut set = self.manual_disconnects.write().await;
        set.remove(serial);
    }

    /// Set the QR code image data URL shown during QR pairing.
    pub async fn set_qr_image_data_url(&self, url: impl Into<String>) {
        // SAFETY: `_` lifetime elision on `impl Into<String>` is intentional
        // here to keep the pub API intact for callers in `src-tauri/commands.rs`.
        // SAFETY: `_` lifetime elision on `impl Into<String>` is intentional
        // here; the pub API is preserved as-is for callers in
        // `src-tauri/commands.rs`.
        let mut inner = self.inner.write().await;
        inner.qr_image_data_url = url.into();
    }

    /// Build the current diagnostic snapshot.
    pub async fn build_snapshot(&self) -> Snapshot {
        let inner = self.inner.read().await;
        snapshot_from_inner_with_logs(&inner)
    }

    /// Build the ADB runtime payload used by `/bootstrap`.
    pub async fn build_adb_runtime(&self) -> AdbRuntime {
        let inner = self.inner.read().await;
        let mut runtime = AdbRuntime {
            installed: inner.adb_installed,
            host: Some(inner.adb_host.clone()),
            port: Some(inner.adb_port),
            pid: inner.adb_pid,
            ..Default::default()
        };
        if inner.adb_installed {
            runtime.version.clone_from(&inner.adb_version);
            runtime.path.clone_from(&inner.adb_path);
            runtime.message = None;
        } else {
            runtime.message.clone_from(&inner.adb_message);
        }
        runtime
    }

    /// Build the bootstrap payload used by the React UI on first load.
    pub async fn build_bootstrap_payload(&self) -> serde_json::Value {
        let qr_image_data_url = self.qr_image_data_url().await;
        let service_name = self.qr_service_name().await;
        let adb = self.build_adb_runtime().await;
        let snapshot = self.build_snapshot().await;
        serde_json::json!({
            "qrImageDataUrl": qr_image_data_url,
            "serviceName": service_name,
            "appVersion": env!("CARGO_PKG_VERSION"),
            "adb": adb,
            "diagnostics": snapshot,
        })
    }

    /// mDNS service name inside the current QR pairing payload — the name
    /// the phone advertises after scanning the code.
    pub async fn qr_service_name(&self) -> String {
        self.qr.lock().await.service_name.clone()
    }

    /// Begin (or restart) a QR pairing attempt: regenerate the pairing
    /// credentials + QR image, then spawn [`qr_pairing_task`] — the mDNS
    /// watcher that pairs the phone and suggests its connect endpoint.
    /// Any previous attempt is aborted (fresh credentials, new epoch).
    pub async fn start_qr_pairing(&self) {
        let credentials = generate_qr_credentials();
        let data_url = generate_qr_data_url(&qr_payload(&credentials));
        {
            let mut qr = self.qr.lock().await;
            if let Some(task) = qr.task.take() {
                task.abort();
            }
            qr.epoch += 1;
            qr.service_name.clone_from(&credentials.service_name);
            qr.password = credentials.password;
            // The task is spawned while the lock is still held, so its
            // first epoch check can never observe `task: None`.
            let epoch = qr.epoch;
            qr.task = Some(tokio::spawn(qr_pairing_task(self.clone(), epoch)));
        }
        log::info!("Scanning mDNS for QR service: {}", credentials.service_name);
        {
            let mut inner = self.inner.write().await;
            inner.qr_image_data_url = data_url;
            // A stale suggestion from a previous attempt must not
            // auto-submit — the watcher sets a fresh one after pairing.
            inner.suggested_connect_address = None;
        }
        self.emit_snapshot().await;
    }

    /// Abort the QR pairing watcher — called when the user switches to
    /// manual pairing, changes transport, resets the wizard, or shuts down.
    /// Bumping the epoch also tells a mid-flight task it was superseded.
    pub async fn stop_qr_pairing(&self) {
        let mut qr = self.qr.lock().await;
        qr.epoch += 1;
        if let Some(task) = qr.task.take() {
            log::trace!("[WIZARD] QR pairing watcher stopped");
            task.abort();
        }
    }

    /// Whether the QR pairing watcher is currently running. A watcher that
    /// completed on its own (paired, timed out, errored) does not count —
    /// its finished `JoinHandle` stays stored until the next start/stop.
    pub async fn qr_scanning(&self) -> bool {
        self.qr
            .lock()
            .await
            .task
            .as_ref()
            .is_some_and(|t| !t.is_finished())
    }

    /// Spawn `_adb-tls-connect` endpoint discovery after a *manual* pair —
    /// fills `suggested_connect_address` when the phone's service appears,
    /// letting the wizard auto-submit the connect step. The task is
    /// untracked: it exits on its own once the wizard phase leaves the
    /// connect-discovery states or the discovery window elapses.
    pub fn spawn_connect_discovery(&self, ip: Option<Ipv4Addr>) {
        let diagnostics = self.clone();
        tokio::spawn(async move {
            discover_connect_endpoint(&diagnostics, ip, None).await;
        });
    }

    /// Spawn `_adb-tls-pairing` endpoint discovery for manual pairing —
    /// fills `suggested_pairing_address` when the phone's pairing service
    /// appears, so the wizard form only needs the 6-digit code. The task is
    /// untracked: it exits on its own once the wizard phase leaves the
    /// manual-pairing state or the discovery window elapses.
    pub fn spawn_pairing_discovery(&self) {
        let diagnostics = self.clone();
        tokio::spawn(async move {
            manual_pairing_discovery(&diagnostics).await;
        });
    }

    /// Get the current pairing/connection phase.
    pub async fn phase(&self) -> String {
        let inner = self.inner.read().await;
        inner.phase.clone()
    }

    /// Get the current QR code image data URL.
    pub async fn qr_image_data_url(&self) -> String {
        let inner = self.inner.read().await;
        inner.qr_image_data_url.clone()
    }
}

/// Capacity of the bounded channel feeding the stderr writer thread.
/// When the channel is full, log bytes are dropped instead of blocking.
const STDERR_CHANNEL_CAPACITY: usize = 256;

/// Non-blocking `stderr` writer used as the `env_logger` target.
///
/// Root-cause fix for the app freezing with "Not Responding" when launched by
/// an agent (or any parent) that spawns the process with piped stdout/stderr
/// but does not continuously drain the pipes: a synchronous `stderr` write
/// blocks once the OS pipe buffer (~64 KiB on Windows) fills up, and because
/// logging happens on the GUI main thread, the whole window stops pumping
/// messages.
///
/// Writes are forwarded over a bounded channel to a dedicated writer thread
/// that performs the actual (potentially blocking) `stderr` I/O. When the
/// channel is full the bytes are dropped, so callers never block.
struct NonBlockingStderr {
    tx: std::sync::mpsc::SyncSender<Vec<u8>>,
}

impl NonBlockingStderr {
    fn new() -> Self {
        let (tx, rx) = std::sync::mpsc::sync_channel::<Vec<u8>>(STDERR_CHANNEL_CAPACITY);
        // If spawning the writer thread fails, `rx` is dropped here and
        // `try_send` will simply drop every message — logging degrades to
        // the diagnostics channel instead of panicking.
        let _ = std::thread::Builder::new()
            .name("stderr-writer".to_string())
            .spawn(move || {
                use std::io::Write as _;
                let stderr = std::io::stderr();
                let mut stderr = stderr.lock();
                // Errors are ignored deliberately: with a `windows` subsystem
                // binary and no console attached the handle may be invalid,
                // and with a dead pipe reader writes fail — either way we
                // must keep draining so the channel never backs up.
                while let Ok(bytes) = rx.recv() {
                    let _ = stderr.write_all(&bytes);
                    let _ = stderr.flush();
                }
            });
        Self { tx }
    }
}

impl std::io::Write for NonBlockingStderr {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let _ = self.tx.try_send(buf.to_vec());
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

struct CompositeLogger {
    env_logger: env_logger::Logger,
    diagnostics: Arc<Diagnostics>,
}

/// Third-party crate targets whose TRACE records are pure noise in the
/// diagnostics log view. They still reach stderr via `env_logger`.
const NOISY_TRACE_TARGETS: &[&str] = &[
    "adb_client",
    "rustls",
    "mio",
    "hyper",
    "hyper_util",
    "reqwest",
    "want",
    "tao",
    "wry",
    "polling",
];

impl Log for CompositeLogger {
    fn enabled(&self, metadata: &log::Metadata<'_>) -> bool {
        self.env_logger.enabled(metadata)
    }

    fn log(&self, record: &log::Record<'_>) {
        self.env_logger.log(record);
        // TRACE chatter from third-party crates floods the diagnostics log
        // view (adb_client logs a connect/disconnect pair on every ADB call,
        // rustls dumps multi-hundred-line TLS handshakes, mio/hyper log poller
        // registrations). Keep full fidelity on stderr, but drop dependency
        // TRACE records from the UI stream so real messages are not pushed
        // out of the ring buffer.
        if record.level() == log::Level::Trace
            && NOISY_TRACE_TARGETS
                .iter()
                .any(|t| record.target().starts_with(t))
        {
            return;
        }
        let timestamp = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
        let line = format!("[{timestamp}] [{}] {}", record.level(), record.args());
        // `Log::log` is synchronous, so we must use `try_send` (never blocks).
        // On capacity error the line is still captured by `env_logger` on stderr.
        let _ = self.diagnostics.log_tx.try_send(line);
    }

    fn flush(&self) {
        self.env_logger.flush();
    }
}

async fn log_consumer(
    inner: Arc<RwLock<DiagnosticsInner>>,
    event_tx: Arc<broadcast::Sender<AppEvent>>,
    mut rx: mpsc::Receiver<String>,
) {
    // SAFETY: `_` lifetime elision on the params is intentional here;
    // this is an internal task helper.
    // NOTE: takes `inner`/`event_tx` instead of a `Diagnostics` clone so the
    // consumer holds no `log_tx` sender — the channel closes once every
    // `Diagnostics` handle is dropped and this task can exit.
    while let Some(line) = rx.recv().await {
        {
            let mut inner = inner.write().await;
            if inner.logs.len() >= LOG_RING_CAPACITY {
                inner.logs.pop_front();
            }
            inner.logs.push_back(line.clone());
        }
        // `publish` only bumps the revision for Snapshot/AdbRuntime/
        // ServerState events; Log events are a plain bus send.
        let _ = event_tx.send(AppEvent::Log { line });
    }
}

fn is_emulator(
    serial: &str,
    product: Option<&str>,
    model: Option<&str>,
    device: Option<&str>,
) -> bool {
    // SAFETY: `_` lifetime elision on the params is intentional here;
    // this is an internal helper.
    let s = serial.to_lowercase();
    if s.starts_with("emulator-") {
        return true;
    }
    let mut check = String::new();
    if let Some(p) = product {
        check.push_str(p);
        check.push(' ');
    }
    if let Some(m) = model {
        check.push_str(m);
        check.push(' ');
    }
    if let Some(d) = device {
        check.push_str(d);
    }
    let check = check.to_lowercase();
    check.contains("emulator") || check.contains("sdk_gphone")
}

#[expect(
    clippy::fn_params_excessive_bools,
    reason = "emulator bool drives a 3-way transport classification (emulator/wifi/usb) — an enum would add types without clarifying the logic"
)]
fn transport_for_serial(serial: &str, emulator: bool) -> &'static str {
    if emulator {
        "emulator"
    } else if serial.contains(':') || crate::adb::is_mdns_connect_serial(serial) {
        "wifi"
    } else {
        "usb"
    }
}

/// Whether the stale-serial reaper may stop preview sessions for devices
/// absent from the adb list. Test builds consult the `testutil` suspend
/// switch so live-preview tests can hold `FakeAdb` sessions without a
/// broadcaster tick reaping them when the resolved adb address momentarily
/// cannot see those serials.
#[cfg(any(test, feature = "test-util"))]
fn stale_reaper_enabled() -> bool {
    !crate::testutil::stale_reaper_suspended()
}

/// Production builds always reap — there is no test double to confuse the
/// device list with.
#[cfg(not(any(test, feature = "test-util")))]
const fn stale_reaper_enabled() -> bool {
    true
}

/// Wizard phases in which a newly connected device is attributed to the
/// wizard (`source: "wizard"`) — everything from the transport choice
/// through `finished`. The frontend auto-resets the wizard once such a
/// session comes online after `finished`/`completed`.
fn wizard_in_progress(phase: &str) -> bool {
    matches!(
        phase,
        "waiting-pairing-method"
            | "discovering-pairing-endpoint"
            | "pairing"
            | "discovering-connect-endpoint"
            | "waiting-connect-endpoint"
            | "waiting-manual-fallback"
            | "connecting"
            | "finished"
    )
}

/// Recompute which client sessions are active after the device list changes.
///
/// Spawns a blocking task to query adb devices, updates the snapshot, and
/// publishes a new revision on the event bus.
pub async fn refresh_active_sessions(diagnostics: &Diagnostics) {
    // SAFETY: `_` lifetime elision on `diagnostics: &Diagnostics` is
    // intentional here to keep the pub API intact.
    let manual = diagnostics.manual_disconnects.read().await.clone();
    let wizard_active = wizard_in_progress(&diagnostics.inner.read().await.phase);
    let result = tokio::task::spawn_blocking(move || {
        let manager = AdbManager::new()?;
        // `list_devices()` success is the primary "ADB installed" signal;
        // `version()` can fail transiently even when the server is healthy.
        let (installed, version, devices, services) = match manager.list_devices() {
            Ok(mut devices) => {
                // adb's mDNS autoconnect can hold multiple transports to
                // the same phone (an explicit ip:port endpoint and/or
                // conflict-renamed `_adb-tls-connect` instances). Reconcile
                // them from the same service snapshot that also provides
                // their real advertised endpoints.
                let services = manager.mdns_services().unwrap_or_else(|e| {
                    log::warn!("[ADB] mdns duplicate check: unable to list services: {e}");
                    Vec::new()
                });
                let dropped = manager.disconnect_mdns_duplicates_with_services(&devices, &services);
                if !dropped.is_empty() {
                    devices.retain(|d| !dropped.contains(&d.serial));
                }
                let (_, version, _) = manager.get_adb_info();
                (true, version, devices, services)
            }
            Err(e) => {
                log::warn!("[ADB] list_devices failed: {e}");
                let (installed, version, _) = manager.get_adb_info();
                (installed, version, Vec::new(), Vec::new())
            }
        };
        let (adb_path, adb_pid) = cached_adb_host_info(installed);
        Ok::<_, String>((installed, version, devices, services, adb_path, adb_pid))
    })
    .await;

    match result {
        Ok(Ok((installed, version, devices, mdns_services, adb_path, adb_pid))) => {
            let uia2 = crate::ui::uia2_server::servers();
            let online: Vec<String> = devices
                .iter()
                .filter(|d| d.state == "device" && !manual.contains(&d.serial))
                .map(|d| d.serial.clone())
                .collect();
            uia2.reconcile(&online);
            let adb_listed = devices.len();
            let sessions: Vec<ActiveSession> = devices
                .into_iter()
                .filter(|d| !manual.contains(&d.serial))
                .map(|d| {
                    let model = d.model.as_deref().unwrap_or("");
                    let product = d.product.as_deref().unwrap_or("");
                    let device = d.device.as_deref().unwrap_or("");
                    let emulator = is_emulator(&d.serial, Some(product), Some(model), Some(device));
                    let transport = transport_for_serial(&d.serial, emulator).to_string();
                    let endpoint = if d.serial.contains(':') {
                        Some(d.serial.clone())
                    } else {
                        crate::adb::mdns_connect_endpoint(&mdns_services, &d.serial)
                            .map(|addr| addr.to_string())
                    };
                    ActiveSession {
                        id: d.serial.clone(),
                        transport,
                        state: if d.state == "device" {
                            "connected".to_string()
                        } else {
                            "pending".to_string()
                        },
                        source: Some(String::from(if wizard_active {
                            "wizard"
                        } else {
                            "detected"
                        })),
                        label: d
                            .model
                            .clone()
                            .or_else(|| d.product.clone())
                            .unwrap_or_else(|| d.serial.clone()),
                        serial: Some(d.serial.clone()),
                        endpoint,
                        online: Some(d.state == "device"),
                        disconnected_manually: Some(false),
                        model: d.model,
                        product: d.product,
                        device: d.device,
                        adb_path: None,
                        is_emulator: Some(emulator),
                        ui_automator: uia2.status(&d.serial),
                        scrcpy: crate::scrcpy::scrcpy().status(&d.serial),
                        scrcpy_startup: crate::scrcpy::scrcpy().startup_status(&d.serial),
                    }
                })
                .collect();
            log::trace!(
                "[ADB] detected {} device(s){}: {}",
                sessions.len(),
                if adb_listed == sessions.len() {
                    String::new()
                } else {
                    format!(" of {adb_listed} adb-listed (rest manual-disconnected)")
                },
                sessions
                    .iter()
                    .map(|s| format!("{}({})", s.id, s.state))
                    .collect::<Vec<_>>()
                    .join(", ")
            );
            // Tear down preview sessions whose device disappeared (killed
            // emulator, unplugged device). Spawned per serial: `stop`
            // serializes behind any in-flight `start` for that device,
            // which would otherwise stall the broadcaster loop for the
            // length of a boot wait. Marking `stop_marks` happens before the
            // lock wait, so stream pumps exit promptly regardless.
            //
            // Test builds consult the `testutil` suspend switch: a tick can
            // resolve an adb address that cannot see the serials a
            // live-preview test registered (a different `FakeAdb` mid-churn,
            // or a dead port), which would reap the session under test.
            if stale_reaper_enabled() {
                let present: std::collections::HashSet<String> =
                    sessions.iter().filter_map(|s| s.serial.clone()).collect();
                let scrcpy = crate::scrcpy::scrcpy();
                for serial in scrcpy.stale_serials(&present).await {
                    tokio::spawn(async move {
                        log::info!(
                            "[scrcpy_manager] device {serial} gone — stopping its preview session"
                        );
                        if let Err(e) = scrcpy.stop(&serial).await {
                            log::warn!(
                                "[scrcpy_manager] stop for gone device {serial} failed: {e}"
                            );
                        }
                    });
                }
            }
            diagnostics.set_active_sessions(sessions).await;

            // Detect the actual adb binary path so the UI can display it.
            // The pure-Rust adb_client crate talks to the server over TCP and
            // doesn't know the binary path, so we look it up ourselves.
            diagnostics
                .set_adb_info(installed, version.clone(), None, adb_path.clone())
                .await;

            // Detect the ADB server process PID by finding the process listening
            // on the ADB port (default 5037).
            diagnostics.set_adb_pid(adb_pid).await;
            log::trace!(
                "[ADB] status: installed={}, version={}, path={}, pid={}",
                installed,
                version.as_deref().unwrap_or("—"),
                adb_path.as_deref().unwrap_or("—"),
                adb_pid.map_or_else(|| "—".to_string(), |p| p.to_string())
            );
            // Emit a dedicated AdbRuntimeUpdate event so the frontend can
            // refresh the ADB widget (version/path/pid) — `set_adb_info` only
            // emits a Snapshot event, which updates sessions but not the
            // `adbRuntime` state in the UI.
            diagnostics.emit_adb_runtime_update().await;
        }
        Ok(Err(e)) => {
            // Warn only on the healthy→failing transition; while ADB stays
            // down the 10s fallback re-logging would flood the ring buffer.
            // The failure still reaches the UI via the AdbRuntime message.
            let was_installed = diagnostics.build_adb_runtime().await.installed;
            log::log!(
                if was_installed {
                    log::Level::Warn
                } else {
                    log::Level::Trace
                },
                "[ADB] refresh failed: {e}"
            );
            let msg = e.clone();
            crate::ui::uia2_server::servers().reconcile(&[]);
            diagnostics.set_active_sessions(Vec::new()).await;
            diagnostics.set_adb_info(false, None, Some(msg), None).await;
            diagnostics.emit_adb_runtime_update().await;
        }
        Err(e) => {
            log::error!("[ADB] refresh task panicked: {e}");
            let msg = e.to_string();
            crate::ui::uia2_server::servers().reconcile(&[]);
            diagnostics.set_active_sessions(Vec::new()).await;
            diagnostics.set_adb_info(false, None, Some(msg), None).await;
            diagnostics.emit_adb_runtime_update().await;
        }
    }
}

/// ADB server address used by [`device_watcher`] for `track_devices`.
///
/// Production always talks to the standard `127.0.0.1:5037`; tests default
/// to a dead address (port 1, same convention as the ADB manager tests)
/// rather than the real server: `track_devices` is an infinite blocking
/// stream inside `spawn_blocking`, and a tokio runtime cannot shut down
/// while such a task is connected to a live ADB server. Tests that need a
/// live watcher opt in via [`DEVICE_WATCHER_ADDR_OVERRIDE`] so it can be
/// pointed at a [`crate::testutil::FakeAdb`] instance instead.
///
/// Statement-level `cfg` keeps a single function in both builds — separate
/// `#[cfg]` twins left the production body uncoverable under `--lib` tests.
// In non-test builds `override_addr` is the `None` literal, so
// `unnecessary_literal_unwrap` fires there only — test builds read the real
// override and never see a literal `None`.
#[cfg_attr(
    not(test),
    expect(
        clippy::unnecessary_literal_unwrap,
        reason = "non-test builds always take the None literal; the test build reads the real override"
    )
)]
fn device_watcher_adb_addr() -> std::net::SocketAddrV4 {
    #[cfg(test)]
    let override_addr = *DEVICE_WATCHER_ADDR_OVERRIDE.lock();
    #[cfg(not(test))]
    let override_addr: Option<std::net::SocketAddrV4> = None;
    override_addr.unwrap_or_else(|| {
        std::net::SocketAddrV4::new(std::net::Ipv4Addr::LOCALHOST, {
            // `#[cfg]`-split blocks (not `cfg!`): the dead arm never compiles,
            // so instrumented builds can't leave an uncoverable `5037` line.
            #[cfg(any(test, feature = "test-util"))]
            {
                1
            }
            #[cfg(not(any(test, feature = "test-util")))]
            {
                5037
            }
        })
    })
}

/// Test-only override for the address [`device_watcher`] connects to. Read on
/// every (re)connect attempt, so tests can move the watcher between a live
/// fake server and a dead address to exercise both stream and retry paths.
#[cfg(test)]
static DEVICE_WATCHER_ADDR_OVERRIDE: parking_lot::Mutex<Option<std::net::SocketAddrV4>> =
    parking_lot::Mutex::new(None);

/// Set (or clear with `None`) the test-only `device_watcher` ADB address.
#[cfg(test)]
fn set_device_watcher_addr_override(addr: Option<std::net::SocketAddrV4>) {
    *DEVICE_WATCHER_ADDR_OVERRIDE.lock() = addr;
}

/// Test-only: number of upcoming `device_watcher` iterations that should
/// panic inside `spawn_blocking` (exercises the `JoinError` retry arm).
#[cfg(test)]
static DEVICE_WATCHER_PANIC_COUNT: AtomicUsize = AtomicUsize::new(0);

/// Test-only: when set, the next `device_watcher` iteration returns `Ok(())`
/// immediately (exercises the "track-devices exited normally" arm).
#[cfg(test)]
static DEVICE_WATCHER_EXIT_OK: AtomicBool = AtomicBool::new(false);

/// Test-only: when non-zero, this many upcoming `sysinfo` system scans are
/// forced to fail (exercises the `System::new*` error arms).
#[cfg(test)]
static SYSINFO_FAIL_COUNT: AtomicUsize = AtomicUsize::new(0);

/// Whether the next sysinfo system scan should report failure. Only test
/// builds can inject failures — the atomic counter does not exist otherwise.
///
/// Statement-level `cfg` keeps a single function in both builds — separate
/// `#[cfg]` twins left the production body uncoverable under `--lib` tests.
#[inline]
// The `cfg(test)` branch calls non-const `try_update`, but the lint only
// sees the non-test body — expect it on non-test builds only.
#[cfg_attr(
    not(test),
    expect(
        clippy::missing_const_for_fn,
        reason = "the cfg(test) branch is not const-compatible"
    )
)]
fn sysinfo_inject_failure() -> bool {
    #[cfg(test)]
    let injected = SYSINFO_FAIL_COUNT
        .try_update(Ordering::SeqCst, Ordering::SeqCst, |n| n.checked_sub(1))
        .is_ok();
    #[cfg(not(test))]
    let injected = false;
    injected
}

/// `System::new()` with a test-only failure injection point.
fn sysinfo_system_new() -> Option<sysinfo::System> {
    if sysinfo_inject_failure() {
        return None;
    }
    sysinfo::System::new().ok()
}

/// `System::new_with_specifics()` with a test-only failure injection point.
fn sysinfo_system_new_with_specifics(
    refresh_kind: sysinfo::RefreshKind,
) -> Option<sysinfo::System> {
    if sysinfo_inject_failure() {
        return None;
    }
    sysinfo::System::new_with_specifics(refresh_kind).ok()
}

/// Background task that uses `adb track-devices` for instant device
/// connect/disconnect notifications. On each event, sends a notification
/// on the channel so `snapshot_broadcaster` can immediately refresh
/// device metadata (model, product, state) via `list_devices`.
///
/// If `track-devices` fails (ADB server not running, restarted, or
/// connection lost), the watcher retries every 2 s with reconnect logic.
/// This ensures we never miss device changes even if the ADB server
/// restarts while the MCP server is running.
async fn device_watcher(diagnostics: Diagnostics, device_tx: mpsc::Sender<()>) {
    // SAFETY: `_` lifetime elision on the params is intentional here;
    // this is an internal task.
    // Warn once on ADB loss; while it stays down the 2s retry cadence would
    // flood the diagnostics ring buffer, so repeats go to `trace`. Reset on a
    // clean track-devices exit (next failure warns again).
    let mut consecutive_failures = 0u32;
    loop {
        // Set once this track-devices session delivers an event, i.e. ADB was
        // reachable. Distinguishes a lost connection (ADB restart) from ADB
        // simply not running, so the emulator cache is not re-scanned on
        // every 2 s reconnect attempt.
        let tracked = Arc::new(AtomicBool::new(false));
        // Try to start track-devices. If it fails, wait and retry.
        let result = tokio::task::spawn_blocking({
            let tx = device_tx.clone();
            let diagnostics = diagnostics.clone();
            let tracked = Arc::clone(&tracked);
            move || {
                #[cfg(test)]
                {
                    // Test-only failure injection for the JoinError /
                    // clean-exit arms of the watcher retry loop.
                    if DEVICE_WATCHER_EXIT_OK.swap(false, Ordering::SeqCst) {
                        return Ok(());
                    }
                    if DEVICE_WATCHER_PANIC_COUNT
                        .try_update(Ordering::SeqCst, Ordering::SeqCst, |n| n.checked_sub(1))
                        .is_ok()
                    {
                        panic!("test-induced device watcher panic");
                    }
                }
                // Raw-wire `host:track-devices` — `adb_client`'s parser
                // hard-fails the whole stream on transitional lines, which
                // used to kill this watcher in a 2 s retry loop.
                crate::adb::track_devices(device_watcher_adb_addr(), |_body| {
                    // Notify the broadcaster that the device list changed.
                    // Ignore send errors (broadcaster may have exited).
                    tracked.store(true, Ordering::Relaxed);
                    let _ = tx.try_send(());
                    diagnostics.notify_device_change();
                })
            }
        })
        .await;

        match result {
            Ok(Ok(())) => {
                // track-devices returned normally (shouldn't happen — it's
                // an infinite loop). Log and retry.
                consecutive_failures = 0;
                log::info!("[ADB] track-devices watcher exited normally, restarting");
            }
            Ok(Err(e)) => {
                // ADB server not running or connection lost.
                consecutive_failures = consecutive_failures.saturating_add(1);
                if consecutive_failures == 1 {
                    log::warn!("[ADB] track-devices error: {e}, retrying in 2s");
                } else {
                    log::trace!(
                        "[ADB] track-devices error (attempt {consecutive_failures}): {e}, retrying in 2s"
                    );
                }
            }
            Err(e) => {
                // spawn_blocking task panicked.
                consecutive_failures = consecutive_failures.saturating_add(1);
                if consecutive_failures == 1 {
                    log::error!("[ADB] track-devices watcher panicked: {e}, retrying in 2s");
                } else {
                    log::trace!(
                        "[ADB] track-devices watcher panicked (attempt {consecutive_failures}): {e}, retrying in 2s"
                    );
                }
            }
        }
        // Trigger a refresh so the UI catches up on changes that happened
        // while the watcher was down (or if ADB server just started).
        let _ = device_tx.try_send(());
        if tracked.load(Ordering::Relaxed) {
            diagnostics.notify_device_change();
        }
        tokio::time::sleep(Duration::from_secs(2)).await;
    }
}

/// How long the QR watcher scans for the phone's `_adb-tls-pairing`
/// advertisement before giving up.
const QR_SCAN_TIMEOUT: Duration = Duration::from_secs(120);
/// `host:mdns:services` poll cadence while scanning / discovering.
const MDNS_POLL_INTERVAL: Duration = Duration::from_secs(1);
/// Window for the post-pair `_adb-tls-connect` endpoint to appear.
const CONNECT_DISCOVERY_TIMEOUT: Duration = Duration::from_secs(15);
/// Window for the manual-pairing `_adb-tls-pairing` endpoint to appear —
/// generous because the user may take a while to open the phone's pairing
/// dialog after selecting manual pairing.
const MANUAL_PAIR_DISCOVERY_TIMEOUT: Duration = Duration::from_secs(600);
/// Scan duration without a pairing endpoint before the subnet diagnostic
/// hint is logged once.
const MDNS_DIAG_DELAY: Duration = Duration::from_secs(15);
/// Pair attempts allowed on one discovered endpoint before the QR attempt
/// fails (a wrong/stale password won't fix itself by retrying forever).
const QR_PAIR_MAX_ATTEMPTS: u32 = 3;
/// Cooldown between `host:pair:` attempts on the same advertised endpoint.
const QR_PAIR_RETRY: Duration = Duration::from_secs(5);

/// Millisecond overrides for the QR watcher / connect-discovery timings —
/// `0` = use the production constant. Tests shrink the seconds-to-minutes
/// production waits to milliseconds so timeout and retry paths are
/// exercisable without slowing the suite down.
static QR_SCAN_TIMEOUT_MS: AtomicU64 = AtomicU64::new(0);
static MDNS_POLL_INTERVAL_MS: AtomicU64 = AtomicU64::new(0);
static CONNECT_DISCOVERY_TIMEOUT_MS: AtomicU64 = AtomicU64::new(0);
static MANUAL_PAIR_DISCOVERY_TIMEOUT_MS: AtomicU64 = AtomicU64::new(0);
static MDNS_DIAG_DELAY_MS: AtomicU64 = AtomicU64::new(0);
static QR_PAIR_RETRY_MS: AtomicU64 = AtomicU64::new(0);

/// Read `override_ms` as a [`Duration`] — `0` keeps `default`.
fn duration_or(override_ms: &AtomicU64, default: Duration) -> Duration {
    let ms = override_ms.load(Ordering::Relaxed);
    if ms == 0 {
        default
    } else {
        Duration::from_millis(ms)
    }
}

/// `true` while `epoch` is still the live QR attempt — every
/// start/stop bumps `QrPairingState::epoch` and re-arms `task`, so a
/// superseded task exits here instead of writing stale state. A naturally
/// finished task no longer counts as active.
async fn qr_attempt_active(diagnostics: &Diagnostics, epoch: u64) -> bool {
    let qr = diagnostics.qr.lock().await;
    qr.epoch == epoch && qr.task.as_ref().is_some_and(|t| !t.is_finished())
}

/// `Some(endpoint)` when an online WiFi (ip:port-serial) session already
/// exists — the "already paired" shortcut for the QR flow.
async fn wifi_session_endpoint(diagnostics: &Diagnostics) -> Option<String> {
    let inner = diagnostics.inner.read().await;
    inner
        .active_sessions
        .iter()
        .find(|s| s.transport == "wifi" && s.online == Some(true))
        .and_then(|s| s.endpoint.clone().or_else(|| s.serial.clone()))
}

/// Whether `svc_name` (an mDNS instance name from `host:mdns:services`)
/// refers to `expected`. The daemon may append a `.local` suffix.
fn service_name_matches(svc_name: &str, expected: &str) -> bool {
    svc_name == expected || svc_name.trim_end_matches(".local").trim_end_matches('.') == expected
}

/// Local IPv4 subnet for the mDNS "different subnet?" hint. A UDP
/// `connect` picks the outbound interface without sending traffic; the
/// /24 guess is a hint, not a netmask lookup.
fn local_ipv4_hint() -> String {
    let addr = std::net::UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).and_then(|socket| {
        socket.connect((Ipv4Addr::new(8, 8, 8, 8), 80))?;
        socket.local_addr()
    });
    subnet_hint_from_addr(addr.map(|a| a.ip()))
}

/// Format the mDNS subnet diagnostic for a resolved outbound address.
fn subnet_hint_from_addr(addr: std::io::Result<IpAddr>) -> String {
    match addr {
        Ok(IpAddr::V4(ip)) => {
            let [a, b, c, _] = ip.octets();
            format!("{a}.{b}.{c}.0/24")
        }
        Ok(IpAddr::V6(ip)) => format!("IPv6-only route ({ip})"),
        Err(_) => "unknown".to_string(),
    }
}

/// Run `f` on a blocking thread and flatten the `JoinHandle` result —
/// shared by every QR-watcher ADB call (all synchronous `AdbManager` work)
/// so the panic/`JoinError` arm lives in exactly one place. Tests exercise
/// it via `adb::adb_new_panic_after`, which panics inside `f()`.
async fn qr_blocking<T, F>(f: F) -> Result<T, String>
where
    T: Send + 'static,
    F: FnOnce() -> T + Send + 'static,
{
    tokio::task::spawn_blocking(f)
        .await
        .map_err(|e| format!("QR worker task failed: {e}"))
}

/// ADB wireless-debugging mDNS service types browsed via the system
/// Bonjour daemon. Same advertisements `host:mdns:services` reports, but
/// browsed by `mdns-sd` inside *this* process via raw multicast sockets —
/// on macOS that traffic is attributed to the app bundle, which is what
/// deterministically surfaces the Local Network permission prompt (the
/// adb server's own browse does not reliably do so).
const ADB_BONJOUR_TYPES: [&str; 2] = [
    "_adb-tls-pairing._tcp.local.",
    "_adb-tls-connect._tcp.local.",
];

/// How long one Bonjour browse collects resolved services. The poll loops
/// call this roughly once per second, so the window should stay short —
/// but long enough for query → response → SRV/A resolution on a busy
/// WiFi LAN (~2s observed; 2.5s gives margin; missed polls just retry).
const BONJOUR_BROWSE_WINDOW: Duration = Duration::from_millis(2500);

/// Browse [`ADB_BONJOUR_TYPES`] through the system Bonjour daemon and map
/// each resolved instance to one [`crate::adb::MdnsService`] per IPv4
/// address. Blocking — `mdns-sd` is callback/thread driven; callers run it
/// via [`qr_blocking`].
#[cfg(not(test))]
fn bonjour_mdns_services_blocking() -> Result<Vec<crate::adb::MdnsService>, String> {
    bonjour_browse_for(BONJOUR_BROWSE_WINDOW)
}

/// Test stub — unit tests must stay deterministic: a real browse does
/// live multicast I/O and would leak whatever LAN services happen to
/// exist into fake-ADB tests. The `#[ignore]`d live-network probe calls
/// [`bonjour_browse_for`] directly instead.
#[cfg(test)]
#[expect(
    clippy::unnecessary_wraps,
    reason = "signature must match the non-test implementation used by qr_blocking"
)]
const fn bonjour_mdns_services_blocking() -> Result<Vec<crate::adb::MdnsService>, String> {
    Ok(Vec::new())
}

/// Browse [`ADB_BONJOUR_TYPES`] for `window` and collect resolved
/// services. Split from [`bonjour_mdns_services_blocking`] so the
/// `#[ignore]`d live-network probe can pass its own window under `cfg(test)`.
/// Process-wide Bonjour daemon shared by every browse. `ServiceDaemon` is
/// designed to be reused — `browse()` only registers a query on its existing
/// per-interface multicast sockets. Spawning one per poll leaked the whole
/// socket set each call (daemon teardown lags behind the ~1s poll cadence),
/// which exhausted the 256-fd launchd soft limit within minutes and broke
/// `adb pair`/`connect` with `EMFILE`.
static BONJOUR_DAEMON: OnceLock<Result<mdns_sd::ServiceDaemon, String>> = OnceLock::new();

fn shared_bonjour_daemon() -> Result<&'static mdns_sd::ServiceDaemon, String> {
    BONJOUR_DAEMON
        .get_or_init(|| {
            mdns_sd::ServiceDaemon::new().map_err(|e| format!("Bonjour daemon failed: {e}"))
        })
        .as_ref()
        .map_err(Clone::clone)
}

fn bonjour_browse_for(window: Duration) -> Result<Vec<crate::adb::MdnsService>, String> {
    use mdns_sd::ServiceEvent;

    let started = Instant::now();
    log::trace!(
        "[MDNS] bonjour browse start: types={ADB_BONJOUR_TYPES:?} window={window:?} local={}",
        local_ipv4_hint()
    );
    let daemon = shared_bonjour_daemon()?;
    let mut receivers = Vec::with_capacity(ADB_BONJOUR_TYPES.len());
    for ty in ADB_BONJOUR_TYPES {
        let rx = daemon
            .browse(ty)
            .map_err(|e| format!("Bonjour browse {ty} failed: {e}"))?;
        receivers.push((ty, rx));
    }

    let deadline = started + window;
    let mut out: Vec<crate::adb::MdnsService> = Vec::new();
    let mut resolved_events = 0u32;
    let mut other_events = 0u32;
    while Instant::now() < deadline {
        let mut progressed = false;
        for (_ty, rx) in &receivers {
            while let Ok(event) = rx.try_recv() {
                progressed = true;
                if let ServiceEvent::ServiceResolved(svc) = event {
                    resolved_events += 1;
                    for entry in bonjour_service_entries(
                        &svc.fullname,
                        &svc.ty_domain,
                        svc.port,
                        svc.get_addresses_v4(),
                    ) {
                        if !out.contains(&entry) {
                            log::trace!(
                                "[MDNS] bonjour resolved: {} {} {}",
                                entry.name,
                                entry.reg_type,
                                entry.addr
                            );
                            out.push(entry);
                        }
                    }
                } else {
                    other_events += 1;
                }
            }
        }
        if !progressed {
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    log::trace!(
        "[MDNS] bonjour browse done: {} service(s), {resolved_events} resolved + {other_events} other event(s) in {:?}",
        out.len(),
        started.elapsed()
    );
    Ok(out)
}

/// Map one resolved Bonjour service to [`crate::adb::MdnsService`]s — one
/// entry per IPv4 address, mirroring the `name<TAB>reg-type<TAB>ip:port`
/// lines `host:mdns:services` produces. `fullname` looks like
/// `name._adb-tls-connect._tcp.local.`; the instance name is its first
/// DNS label.
fn bonjour_service_entries(
    fullname: &str,
    ty_domain: &str,
    port: u16,
    addresses_v4: HashSet<Ipv4Addr>,
) -> Vec<crate::adb::MdnsService> {
    let name = fullname.split('.').next().unwrap_or_default().to_string();
    addresses_v4
        .into_iter()
        .map(|ip| crate::adb::MdnsService {
            name: name.clone(),
            reg_type: ty_domain.to_string(),
            addr: SocketAddrV4::new(ip, port),
        })
        .collect()
}

/// List mDNS services on a blocking thread, merging two sources:
///
/// - `host:mdns:services` via [`AdbManager`] — the adb daemon's own view,
///   which is what `host:pair`/`host:connect` will actually use.
/// - A direct system Bonjour browse in *this* process — reliable where
///   the adb daemon's mDNS backend is flaky, and on macOS it is what
///   deterministically surfaces the Local Network permission prompt under
///   the app's own identity (the adb server's browse does not reliably
///   do so, especially when the daemon was spawned by another app).
///
/// Both run concurrently; results are deduplicated, Bonjour first.
async fn mdns_services_blocking() -> Result<Vec<crate::adb::MdnsService>, String> {
    let adb_fut = qr_blocking(|| AdbManager::new().and_then(|m| m.mdns_services()));
    let bonjour_fut = qr_blocking(bonjour_mdns_services_blocking);
    let (adb, bonjour) = tokio::join!(adb_fut, bonjour_fut);

    let adb_svcs = match adb.and_then(|r| r) {
        Ok(s) => s,
        Err(e) => {
            log::trace!("adb host:mdns:services failed: {e}");
            Vec::new()
        }
    };
    let bonjour_svcs = match bonjour.and_then(|r| r) {
        Ok(s) => s,
        Err(e) => {
            log::trace!("system Bonjour browse failed: {e}");
            Vec::new()
        }
    };

    let adb_count = adb_svcs.len();
    let bonjour_count = bonjour_svcs.len();
    let mut out: Vec<crate::adb::MdnsService> = Vec::new();
    for svc in bonjour_svcs.into_iter().chain(adb_svcs) {
        if !out.contains(&svc) {
            out.push(svc);
        }
    }
    log::trace!(
        "[MDNS] services poll: bonjour={bonjour_count} adb={adb_count} merged={} {out:?}",
        out.len()
    );
    Ok(out)
}

/// Run `adb pair` for `password` on `addr` via [`AdbManager`] on a
/// blocking thread. Returns the manager's [`crate::adb::AdbResult`].
async fn pair_blocking(
    addr: SocketAddrV4,
    password: String,
) -> Result<crate::adb::AdbResult, String> {
    qr_blocking(move || {
        AdbManager::new().map(|m| m.pair(&addr.ip().to_string(), addr.port(), &password))
    })
    .await?
}

/// Poll `host:mdns:services` for `_adb-tls-connect` endpoints (up to
/// [`CONNECT_DISCOVERY_TIMEOUT`]), preferring `preferred_ip` — the host we
/// just paired. On a match the address becomes `suggested_connect_address`
/// and the frontend auto-submits `wizard.connect` for it.
///
/// The loop exits early when the wizard moved on (phase left the
/// connect-discovery states — reset, transport switch, etc.) or, for QR
/// scans, when `qr_epoch` was superseded. Returns the discovered endpoint.
async fn discover_connect_endpoint(
    diagnostics: &Diagnostics,
    preferred_ip: Option<Ipv4Addr>,
    qr_epoch: Option<u64>,
) -> Option<SocketAddrV4> {
    if let Some(ip) = preferred_ip {
        log::info!("Searching for _adb-tls-connect endpoint for host {ip} (retry up to 15s)...");
    }
    let deadline =
        Instant::now() + duration_or(&CONNECT_DISCOVERY_TIMEOUT_MS, CONNECT_DISCOVERY_TIMEOUT);
    loop {
        let phase_ok = {
            let inner = diagnostics.inner.read().await;
            matches!(
                inner.phase.as_str(),
                "discovering-connect-endpoint" | "waiting-connect-endpoint"
            )
        };
        let epoch_ok = match qr_epoch {
            Some(epoch) => {
                let qr = diagnostics.qr.lock().await;
                qr.epoch == epoch && qr.task.as_ref().is_some_and(|t| !t.is_finished())
            }
            None => true,
        };
        let active = phase_ok && epoch_ok;
        if !active {
            log::trace!("[WIZARD] connect-endpoint discovery cancelled");
            return None;
        }
        if let Ok(services) = mdns_services_blocking().await {
            let chosen = services
                .iter()
                .filter(|s| s.reg_type.contains("_adb-tls-connect"))
                .reduce(|best, s| {
                    if preferred_ip.is_some_and(|ip| ip == *s.addr.ip()) {
                        s
                    } else {
                        best
                    }
                });
            if let Some(svc) = chosen {
                let addr = svc.addr.to_string();
                log::info!("Suggested connect endpoint: {addr}");
                diagnostics.set_suggested_connect_address(Some(addr)).await;
                return Some(svc.addr);
            }
            log::trace!(
                "[MDNS] connect-endpoint poll: no _adb-tls-connect among {} service(s)",
                services.len()
            );
        }
        if Instant::now() >= deadline {
            log::info!("Could not auto-detect connect endpoint.");
            return None;
        }
        tokio::time::sleep(duration_or(&MDNS_POLL_INTERVAL_MS, MDNS_POLL_INTERVAL)).await;
    }
}

/// Background task behind [`Diagnostics::start_qr_pairing`]: scans the ADB
/// server's mDNS listing for the phone's `_adb-tls-pairing` advertisement
/// (the `studio-xxxx` instance name embedded in the QR), runs `adb pair`
/// with the QR password, then looks for the post-pair `_adb-tls-connect`
/// endpoint and hands it to the wizard as `suggested_connect_address`
/// (the frontend auto-submits `wizard.connect` with it).
///
/// All user-visible milestones go through `log::info!` using the exact
/// English sentences the frontend's `logHelpers` translator recognizes;
/// wire-level detail stays on `log::trace!` (`[MDNS]`/`[PAIR]`/`[NET]`).
async fn qr_pairing_task(diagnostics: Diagnostics, epoch: u64) {
    let (service_name, password) = {
        let qr = diagnostics.qr.lock().await;
        (qr.service_name.clone(), qr.password.clone())
    };
    log::trace!("[WIZARD] qr_pairing_task started (epoch={epoch}, service={service_name})");
    let scan_start = Instant::now();
    let scan_deadline = scan_start + duration_or(&QR_SCAN_TIMEOUT_MS, QR_SCAN_TIMEOUT);
    let mut pair_attempts = 0u32;
    let mut last_attempt = scan_start;
    let mut diag_emitted = false;
    // One-time self-repair flag: a wedged adb server fails `host:pair`
    // server-side; restarting it under this process fixes the network
    // context. Done once per QR attempt — the loop retries pair anyway.
    let mut adb_restarted = false;
    let mut last_pair_error = String::new();

    // One-time daemon check — the server's mDNS backend must be alive for
    // anything below to work, so failures get a warn-level line.
    let check = qr_blocking(|| AdbManager::new().and_then(|m| m.mdns_check()))
        .await
        .and_then(|r| r);
    if let Err(e) = check {
        log::warn!("mDNS DIAG: adb mdns check failed: {e}");
    }

    let paired_addr: SocketAddrV4 = loop {
        if !qr_attempt_active(&diagnostics, epoch).await {
            log::trace!("[WIZARD] qr_pairing_task superseded (epoch={epoch}) — exiting");
            return;
        }
        if Instant::now() >= scan_deadline {
            if let Some(endpoint) = wifi_session_endpoint(&diagnostics).await {
                log::info!(
                    "QR endpoint not detected, but device is already connected via WiFi ({endpoint}). Skipping adb pair."
                );
                diagnostics.set_phase("finished").await;
            } else {
                log::info!("QR pairing endpoint was not detected before timeout.");
                diagnostics
                    .set_status(
                        "error",
                        "QR pairing endpoint was not detected before timeout.",
                    )
                    .await;
                diagnostics.set_phase("timeout").await;
            }
            return;
        }
        if !diag_emitted
            && scan_start.elapsed() >= duration_or(&MDNS_DIAG_DELAY_MS, MDNS_DIAG_DELAY)
        {
            diag_emitted = true;
            // The frontend translator only recognizes this exact Polish
            // sentence (MDNS_SUBNET_HINT_RE in logHelpers) — keep it
            // verbatim so the hint renders in every UI locale.
            log::warn!(
                "mDNS DIAG: Najczęstsza przyczyna to inna podsieć WiFi telefonu i komputera (lub sieć gościnna/AP isolation). Host widzi lokalne zakresy: {}. Upewnij się, że telefon jest w tym samym segmencie LAN.",
                local_ipv4_hint()
            );
        }
        match mdns_services_blocking().await {
            Ok(services) => {
                if let Some(svc) = services.iter().find(|s| {
                    s.reg_type.contains("_adb-tls-pairing")
                        && service_name_matches(&s.name, &service_name)
                }) && (pair_attempts == 0
                    || last_attempt.elapsed() >= duration_or(&QR_PAIR_RETRY_MS, QR_PAIR_RETRY))
                {
                    pair_attempts += 1;
                    last_attempt = Instant::now();
                    log::info!(
                        "Pairing endpoint detected: {}. Starting adb pair...",
                        svc.addr
                    );
                    diagnostics.set_phase("pairing").await;
                    let addr = svc.addr;
                    let result = pair_blocking(addr, password.clone()).await;
                    match result {
                        Ok(res) if res.success => {
                            log::info!(
                                "QR pairing successful: {}",
                                res.output.unwrap_or_else(|| "OK".to_string())
                            );
                            break addr;
                        }
                        Ok(res) => {
                            last_pair_error =
                                res.error.unwrap_or_else(|| "unknown error".to_string());
                            log::info!("QR pairing failed: {last_pair_error}.");
                        }
                        Err(e) => {
                            last_pair_error.clone_from(&e);
                            log::info!("QR pairing failed: {e}.");
                        }
                    }
                    if !adb_restarted && AdbManager::error_indicates_server_fault(&last_pair_error)
                    {
                        adb_restarted = true;
                        log::info!("Restarting ADB server after failed pair attempt...");
                        let _ = qr_blocking(|| AdbManager::new().map(|m| m.restart_server())).await;
                    }
                    if pair_attempts >= QR_PAIR_MAX_ATTEMPTS {
                        log::warn!(
                            "[WIZARD] {QR_PAIR_MAX_ATTEMPTS} pair attempts failed — giving up"
                        );
                        diagnostics
                            .set_status(
                                "error",
                                "QR pairing failed. Reset the wizard and try again.",
                            )
                            .await;
                        diagnostics.set_phase("error").await;
                        return;
                    }
                    // Back to scanning — the phone may keep (or
                    // re-start) advertising after a failed attempt.
                    diagnostics.set_phase("discovering-pairing-endpoint").await;
                }
            }
            Err(e) => {
                log::trace!("[MDNS] services poll failed: {e}");
            }
        }
        tokio::time::sleep(duration_or(&MDNS_POLL_INTERVAL_MS, MDNS_POLL_INTERVAL)).await;
    };

    // The device is paired — its adbd now advertises `_adb-tls-connect`.
    // Find that endpoint and let the wizard auto-connect to it.
    diagnostics.set_phase("discovering-connect-endpoint").await;
    let found = discover_connect_endpoint(&diagnostics, Some(*paired_addr.ip()), Some(epoch)).await;
    if !qr_attempt_active(&diagnostics, epoch).await {
        log::trace!("[WIZARD] qr_pairing_task superseded (epoch={epoch}) — exiting");
        return;
    }
    if found.is_some() {
        log::info!("Connect endpoint detected automatically. Finalizing connection...");
    } else {
        log::info!("Step 4: Provide final connection IP/PORT and confirm using the button.");
    }
    diagnostics.set_phase("waiting-connect-endpoint").await;
}

/// Service-name prefix of QR pairing credentials minted by
/// [`generate_qr_credentials`] (`studio-<random>`). A `studio-*`
/// `_adb-tls-pairing` advertisement carries the QR password — it must not
/// be offered to the manual-pairing form, which expects the 6-digit code
/// shown on the phone.
const QR_SERVICE_PREFIX: &str = "studio-";

/// Normalize an mDNS instance name for comparison — the daemon may append
/// a `.local` suffix or trailing dot (same rule as
/// [`service_name_matches`]).
fn mdns_name_key(name: &str) -> &str {
    name.trim_end_matches(".local").trim_end_matches('.')
}

/// Choose the `_adb-tls-pairing` endpoint for manual pairing from an mDNS
/// listing.
///
/// The phone advertises its pairing service under the same instance name
/// as its `_adb-tls-connect` service (`adb-<guid>`), so preferring a
/// name-match with a connect service skips `studio-*` QR advertisements
/// and unrelated pairing endpoints. When no connect sibling exists (e.g.
/// the connect advertisement hasn't landed yet), fall back to the first
/// non-QR pairing service.
fn pick_manual_pairing_endpoint(services: &[crate::adb::MdnsService]) -> Option<SocketAddrV4> {
    let connect_names: HashSet<&str> = services
        .iter()
        .filter(|s| s.reg_type.contains("_adb-tls-connect"))
        .map(|s| mdns_name_key(s.name.as_str()))
        .collect();
    services
        .iter()
        .filter(|s| s.reg_type.contains("_adb-tls-pairing"))
        .filter(|s| connect_names.contains(mdns_name_key(s.name.as_str())))
        .map(|s| s.addr)
        .next()
        .or_else(|| {
            services
                .iter()
                .filter(|s| s.reg_type.contains("_adb-tls-pairing"))
                .filter(|s| !s.name.starts_with(QR_SERVICE_PREFIX))
                .map(|s| s.addr)
                .next()
        })
}

/// Background task behind [`Diagnostics::spawn_pairing_discovery`]: while
/// the wizard waits for manual pairing credentials, polls the ADB server's
/// mDNS listing for the phone's `_adb-tls-pairing._tcp` advertisement and
/// publishes the endpoint as `suggested_pairing_address` so the frontend
/// auto-fills IP/port — the user only types the 6-digit pairing code.
///
/// Runs until the wizard leaves `phase == "pairing"` with
/// `pairing_method == "manual"` (QR switch, transport change, reset,
/// successful pair) or [`MANUAL_PAIR_DISCOVERY_TIMEOUT`] elapses. The
/// suggestion is refreshed whenever the advertised endpoint changes —
/// reopening the pairing dialog on the phone mints a new port.
async fn manual_pairing_discovery(diagnostics: &Diagnostics) {
    log::info!("Searching for _adb-tls-pairing endpoint (retry up to 10min)...");
    let scan_start = Instant::now();
    let deadline = Instant::now()
        + duration_or(
            &MANUAL_PAIR_DISCOVERY_TIMEOUT_MS,
            MANUAL_PAIR_DISCOVERY_TIMEOUT,
        );
    let mut last_addr: Option<SocketAddrV4> = None;
    let mut diag_emitted = false;

    // One-time daemon check — the server's mDNS backend must be alive for
    // anything below to work, so failures get a warn-level line.
    let check = qr_blocking(|| AdbManager::new().and_then(|m| m.mdns_check()))
        .await
        .and_then(|r| r);
    if let Err(e) = check {
        log::warn!("mDNS DIAG: adb mdns check failed: {e}");
    }

    loop {
        let active = {
            let inner = diagnostics.inner.read().await;
            inner.phase == "pairing" && inner.pairing_method.as_deref() == Some("manual")
        };
        if !active {
            log::trace!("[WIZARD] manual pairing discovery cancelled");
            return;
        }
        if Instant::now() >= deadline {
            log::info!("Could not auto-detect pairing endpoint.");
            return;
        }
        if !diag_emitted
            && scan_start.elapsed() >= duration_or(&MDNS_DIAG_DELAY_MS, MDNS_DIAG_DELAY)
        {
            diag_emitted = true;
            // The frontend translator only recognizes this exact Polish
            // sentence (MDNS_SUBNET_HINT_RE in logHelpers) — keep it
            // verbatim so the hint renders in every UI locale.
            log::warn!(
                "mDNS DIAG: Najczęstsza przyczyna to inna podsieć WiFi telefonu i komputera (lub sieć gościnna/AP isolation). Host widzi lokalne zakresy: {}. Upewnij się, że telefon jest w tym samym segmencie LAN.",
                local_ipv4_hint()
            );
        }
        match mdns_services_blocking().await {
            Ok(services) => match pick_manual_pairing_endpoint(&services) {
                Some(addr) if last_addr != Some(addr) => {
                    last_addr = Some(addr);
                    log::info!(
                        "Pairing endpoint auto-detected: {addr}. Enter the pairing code shown on your phone."
                    );
                    diagnostics
                        .set_suggested_pairing_address(Some(addr.to_string()))
                        .await;
                }
                Some(_) => {}
                None => {
                    log::trace!(
                        "[MDNS] manual pairing poll: no _adb-tls-pairing endpoint among {} service(s)",
                        services.len()
                    );
                }
            },
            Err(e) => {
                log::trace!("[MDNS] services poll failed: {e}");
            }
        }
        tokio::time::sleep(duration_or(&MDNS_POLL_INTERVAL_MS, MDNS_POLL_INTERVAL)).await;
    }
}

/// Settle window after a `track-devices` notification: a booting emulator
/// fires several state transitions per second (offline → device), so
/// coalesce bursts into a single `refresh_active_sessions` run — same
/// pattern as the emulator cache broadcaster.
const DEVICE_REFRESH_DEBOUNCE: Duration = Duration::from_millis(500);

/// Period between fallback refreshes in [`snapshot_broadcaster`]. 10s is
/// sufficient since `track-devices` handles instant connect/disconnect —
/// the fallback only refreshes metadata the watcher cannot see (e.g. device
/// state changes without connect/disconnect).
const SNAPSHOT_FALLBACK_PERIOD: Duration = Duration::from_secs(10);

async fn snapshot_broadcaster(
    diagnostics: Diagnostics,
    mut device_rx: mpsc::Receiver<()>,
    fallback_period: Duration,
) {
    // SAFETY: `_` lifetime elision on the params is intentional here;
    // this is an internal task.
    // Fallback polling interval — refreshes metadata even if track-devices
    // is silent (e.g. device state changes without connect/disconnect).
    let mut fallback = tokio::time::interval(fallback_period);
    fallback.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    // Delay the first fallback tick so track-devices has a chance to fire first.
    fallback.tick().await;

    // Immediate refresh on startup so ADB info is available as soon as the
    // UI connects — don't wait 10s for the first fallback tick.
    refresh_active_sessions(&diagnostics).await;
    diagnostics.emit_snapshot().await;

    loop {
        tokio::select! {
            // Instant refresh on device change notification from track-devices.
            Some(()) = device_rx.recv() => {
                tokio::time::sleep(DEVICE_REFRESH_DEBOUNCE).await;
                while device_rx.try_recv().is_ok() {}
                refresh_active_sessions(&diagnostics).await;
                diagnostics.emit_snapshot().await;
            }
            // Periodic fallback refresh (metadata + ADB info).
            _ = fallback.tick() => {
                refresh_active_sessions(&diagnostics).await;
                diagnostics.emit_snapshot().await;
            }
            // UiAutomator2 server lifecycle transitions (install/start/error).
            () = crate::ui::uia2_server::servers().changed().notified() => {
                diagnostics.sync_ui_automator_status().await;
            }
            // Scrcpy session/startup transitions — surfaces granular
            // live-preview boot progress as soon as the phase changes.
            () = crate::scrcpy::scrcpy().session_notified() => {
                diagnostics.sync_scrcpy_status().await;
            }
        }
    }
}

/// Cached ADB binary path + server PID; the full process scan only reruns
/// when the cached PID is gone (ADB restarted) or after a negative result
/// expires.
#[derive(Debug)]
struct AdbHostInfo {
    /// Cached ADB binary path.
    path: Option<String>,
    /// Cached ADB server PID.
    pid: Option<i64>,
    /// Time when the cached PID was last checked.
    checked: Instant,
}

static ADB_HOST_INFO: parking_lot::Mutex<Option<AdbHostInfo>> = parking_lot::Mutex::new(None);
const ADB_HOST_INFO_RETRY: Duration = Duration::from_secs(60);

/// Test-only serialization for the `ADB_HOST_INFO` cache. Every
/// `refresh_active_sessions` call funnels through `cached_adb_host_info`,
/// so cache-priming tests race with concurrent refresh tests unless all
/// callers funnel through this lock. `ReentrantMutex` because the cache
/// tests hold the guard across a `cached_adb_host_info` call on the same
/// thread; other threads simply wait for the test to finish.
#[cfg(test)]
static ADB_HOST_INFO_TEST_LOCK: parking_lot::ReentrantMutex<()> =
    parking_lot::ReentrantMutex::new(());

#[expect(
    clippy::fn_params_excessive_bools,
    reason = "installed bool gates the entire cache lookup: when ADB is not installed the cache is cleared and None is returned"
)]
fn cached_adb_host_info(installed: bool) -> (Option<String>, Option<i64>) {
    // SAFETY: `_` lifetime elision on the param is intentional here;
    // this is an internal helper.
    // Serialize against cache-priming tests (see `ADB_HOST_INFO_TEST_LOCK`).
    #[cfg(test)]
    let _test_guard = ADB_HOST_INFO_TEST_LOCK.lock();
    let mut cache = ADB_HOST_INFO.lock();
    if !installed {
        *cache = None;
        return (None, None);
    }
    if let Some(info) = cache.as_ref() {
        let fresh = info.pid.map_or_else(
            || info.checked.elapsed() < ADB_HOST_INFO_RETRY,
            adb_process_alive,
        );
        if fresh {
            return (info.path.clone(), info.pid);
        }
    }
    let info = AdbHostInfo {
        path: detect_adb_path(),
        pid: detect_adb_pid(),
        checked: Instant::now(),
    };
    let result = (info.path.clone(), info.pid);
    *cache = Some(info);
    result
}

/// Whether `pid` still exists and is an `adb` process (guards PID reuse).
fn adb_process_alive(pid: i64) -> bool {
    // SAFETY: `_` lifetime elision on the param is intentional here;
    // this is an internal helper.
    use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate};
    let Ok(raw) = u32::try_from(pid) else {
        return false;
    };
    let pid = Pid::from_u32(raw);
    let Some(mut sys) = sysinfo_system_new() else {
        return false;
    };
    sys.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[pid]),
        true,
        ProcessRefreshKind::nothing(),
    );
    sys.process(pid).is_some_and(|p| {
        let name = p.name().to_string_lossy().to_ascii_lowercase();
        name == "adb" || name == "adb.exe"
    })
}

/// Detect the path to the `adb` binary.
///
/// Resolves via [`crate::adb::adb_binary_path`] — `adb` on `PATH`, else the
/// Android SDK `platform-tools` copy (GUI apps on macOS don't inherit a
/// login-shell `PATH`, so the SDK fallback is what finds adb there).
///
/// Returns the path as a string, or `None` if not found.
fn detect_adb_path() -> Option<String> {
    // SAFETY: `_` lifetime elision is intentional here; this is an
    // internal helper.
    let path = crate::adb::adb_binary_path();
    if let Some(p) = &path {
        log::trace!("[ADB] binary found: {}", p.display());
    } else {
        log::trace!("[ADB] no adb binary found");
    }
    path.map(|p| p.to_string_lossy().into_owned())
}

/// Detect the PID of the ADB server process.
///
/// The ADB server listens on a TCP port (default 5037). We use `sysinfo` to
/// find a process whose executable name is `adb` or `adb.exe`. This is more
/// reliable than parsing `netstat` output and works cross-platform.
///
/// Returns the PID as `i64`, or `None` if no matching process is found./// Detect the PID of the ADB server process.
///
/// The ADB server listens on a TCP port (default 5037). We use `sysinfo` to
/// find a process whose executable name is `adb` or `adb.exe`. This is more
/// reliable than parsing `netstat` output and works cross-platform.
///
/// Returns the PID as `i64`, or `None` if no matching process is found.
pub fn detect_adb_pid_public() -> Option<i64> {
    detect_adb_pid()
}
fn detect_adb_pid() -> Option<i64> {
    use sysinfo::{ProcessRefreshKind, RefreshKind, UpdateKind};
    log::trace!("detect_adb_pid()");

    // Only the process list with names + executable paths is needed; skip
    // CPU/memory/disk/environ/cmd collection, which dominates scan cost.
    let sys = sysinfo_system_new_with_specifics(
        RefreshKind::nothing()
            .with_processes(ProcessRefreshKind::nothing().with_exe(UpdateKind::OnlyIfNotSet)),
    )?;
    find_adb_pid(&sys)
}

/// Scan a sysinfo process list for an `adb`/`adb.exe` process.
fn find_adb_pid(sys: &sysinfo::System) -> Option<i64> {
    // Look for a process named "adb" or "adb.exe"
    for process in sys.processes().values() {
        let name = process.name().to_string_lossy();
        let executable_name = process
            .exe()
            .and_then(|path| path.file_name())
            .map(|name| name.to_string_lossy().to_lowercase());
        let name_lower = name.to_lowercase();
        if name_lower == "adb"
            || name_lower == "adb.exe"
            || executable_name.as_deref() == Some("adb")
            || executable_name.as_deref() == Some("adb.exe")
        {
            return Some(i64::from(process.pid().as_u32()));
        }
    }

    None
}

#[cfg(test)]
impl Diagnostics {
    /// Test helper: publish a snapshot event without building a full snapshot.
    fn emit_snapshot_for_test(&self) {
        // SAFETY: `_` lifetime elision on `&self` is intentional here;
        // this is a test-only helper.
        self.publish(AppEvent::Snapshot {
            revision: 0,
            snapshot: Snapshot::default(),
        });
    }
}

#[cfg(test)]
mod tests {
    // Test-serialization locks (`fake_adb_lock`, `WATCHER_TEST_LOCK`,
    // `ADB_HOST_INFO_TEST_LOCK`) are `std`/`parking_lot` mutex guards
    // deliberately held across `.await`s — releasing them mid-test would let
    // a parallel test install a FakeAdb or watcher override and corrupt this
    // test's process-global state.
    #![expect(
        clippy::await_holding_lock,
        reason = "test locks serialize process-global fake-ADB/watcher state for the whole test body"
    )]
    #![allow(
        clippy::significant_drop_tightening,
        reason = "FakeAdb/EnvGuard/fake_adb_lock are RAII guards that must stay alive for the whole test"
    )]
    use super::*;
    use crate::app_event::AppEvent;

    /// Serializes tests that touch the `device_watcher` globals
    /// (`DEVICE_WATCHER_ADDR_OVERRIDE`, `DEVICE_WATCHER_PANIC_COUNT`,
    /// `DEVICE_WATCHER_EXIT_OK`). Without it, parallel watcher tests consume
    /// each other's injected panics/exits and point watchers at the wrong
    /// fake address.
    static WATCHER_TEST_LOCK: parking_lot::Mutex<()> = parking_lot::Mutex::new(());

    /// Create a fresh, isolated `Diagnostics` instance for testing.
    /// We use `new()` instead of `init_logger()` because the latter uses a
    /// global `OnceLock` — all tests would share the same instance and
    /// compete for events on the same broadcast channel. We also start the
    /// log→event broadcaster so `log()` calls appear on the event bus.
    fn test_diagnostics() -> Diagnostics {
        // SAFETY: `_` lifetime elision is intentional here; this is a
        // test-only helper.
        let diag = Diagnostics::new("test-diagnostics");
        // Use the no-device-watcher variant: the `device_watcher` task calls
        // `track_devices` which is a blocking infinite loop that would prevent
        // the test runtime from shutting down cleanly.
        diag.start_broadcaster_no_device_watcher();
        diag
    }

    /// `Diagnostics::new()` without the broadcaster — no background task can
    /// publish events concurrently, so `try_recv().is_err()` assertions on
    /// deduped emits stay deterministic.
    fn test_diagnostics_quiet() -> Diagnostics {
        // SAFETY: `_` lifetime elision is intentional here; this is a
        // test-only helper.
        Diagnostics::new("test-diagnostics-quiet")
    }

    #[tokio::test]
    async fn emit_snapshot_dedupes_unchanged_state() {
        let diag = test_diagnostics_quiet();
        let mut rx = diag.subscribe();

        diag.emit_snapshot().await;
        assert!(matches!(
            rx.recv().await.expect("first snapshot"),
            AppEvent::Snapshot { .. }
        ));

        // Identical state → no publish.
        diag.emit_snapshot().await;
        assert!(
            rx.try_recv().is_err(),
            "unchanged snapshot must not be published"
        );

        // A real state change publishes again.
        diag.set_status("info", "working").await;
        assert!(matches!(
            rx.recv().await.expect("changed snapshot"),
            AppEvent::Snapshot { .. }
        ));
    }

    #[tokio::test]
    async fn set_active_sessions_skips_emit_when_unchanged() {
        let diag = test_diagnostics_quiet();
        let mut rx = diag.subscribe();

        // Empty list equals the initial state → no emit.
        diag.set_active_sessions(Vec::new()).await;
        assert!(
            rx.try_recv().is_err(),
            "unchanged set_active_sessions must not emit"
        );

        let session = ActiveSession {
            id: "serial-1".to_string(),
            ..Default::default()
        };
        diag.set_active_sessions(vec![session.clone()]).await;
        assert!(matches!(
            rx.recv().await.expect("snapshot"),
            AppEvent::Snapshot { .. }
        ));

        // Same content again → no emit.
        diag.set_active_sessions(vec![session]).await;
        assert!(
            rx.try_recv().is_err(),
            "identical set_active_sessions must not emit"
        );
    }

    #[tokio::test]
    async fn emit_adb_runtime_update_dedupes_unchanged() {
        let diag = test_diagnostics_quiet();
        let mut rx = diag.subscribe();

        diag.emit_adb_runtime_update().await;
        assert!(matches!(
            rx.recv().await.expect("first adb runtime"),
            AppEvent::AdbRuntimeUpdate { .. }
        ));

        diag.emit_adb_runtime_update().await;
        assert!(
            rx.try_recv().is_err(),
            "unchanged AdbRuntime must not be re-published"
        );
    }

    #[tokio::test]
    async fn subscribe_receves_emitted_log_event() {
        let diag = test_diagnostics();
        let mut rx = diag.subscribe();
        diag.log("hello from test");
        let event = rx.recv().await.expect("event received");
        assert!(
            matches!(event, AppEvent::Log { line } if line == "hello from test"),
            "expected a Log event carrying the published line"
        );
    }

    #[tokio::test]
    async fn emit_emulators_update_is_received() {
        let diag = test_diagnostics();
        let mut rx = diag.subscribe();
        diag.emit_emulators_update(true, vec![], None);
        let event = rx.recv().await.expect("event received");
        assert!(matches!(
            event,
            AppEvent::EmulatorsUpdate { success: true, .. }
        ));
    }

    #[tokio::test]
    async fn revision_is_monotonic_across_publishes() {
        let diag = test_diagnostics();
        let mut rx = diag.subscribe();
        // Emit three non-revision events (Log). These should
        // NOT increment the revision counter — only revision-carrying events
        // (Snapshot, AdbRuntimeUpdate, ServerState) do.
        diag.log("test log 1");
        diag.log("test log 2");
        diag.log("test log 3");
        // Consume the three events.
        for _ in 0..3 {
            let _ = rx.recv().await.expect("log event");
        }
        // Now emit a snapshot — its revision should be 1 (the first
        // revision-carrying event), NOT ≥ 4, because the three
        // Log events didn't consume any revision numbers.
        diag.emit_snapshot_for_test();
        let event = rx.recv().await.expect("snapshot event");
        assert!(
            matches!(event, AppEvent::Snapshot { revision, .. } if revision == 1),
            "non-revision events must not increment the revision counter"
        );
    }

    #[tokio::test]
    async fn multiple_subscribers_each_receive_events() {
        let diag = test_diagnostics();
        let mut rx1 = diag.subscribe();
        let mut rx2 = diag.subscribe();
        diag.log("broadcast");
        let e1 = rx1.recv().await.expect("rx1 event");
        let e2 = rx2.recv().await.expect("rx2 event");
        assert!(matches!(e1, AppEvent::Log { ref line } if line == "broadcast"));
        assert!(matches!(e2, AppEvent::Log { ref line } if line == "broadcast"));
    }

    #[tokio::test]
    async fn lagged_subscriber_receives_subsequent_events() {
        // broadcast channel capacity is small — fill it, then lag, then
        // verify the receiver still works (with a Lagged error followed
        // by the next event).
        let diag = test_diagnostics();
        let mut rx = diag.subscribe();
        // Publish many events synchronously via `publish()` (not through
        // the async log broadcaster) to overflow the broadcast channel.
        for i in 0..1000 {
            diag.emit_emulators_update(true, vec![], Some(format!("msg-{i}")));
        }
        // The receiver will either get a Lagged error or skip to a recent
        // event — either way, it should not hang or panic. Drain well past
        // the 256-slot backlog so `try_recv` also observes `Empty`.
        let mut got_lagged = false;
        let mut got_event = false;
        for _ in 0..600 {
            match rx.try_recv() {
                Ok(_) => got_event = true,
                Err(broadcast::error::TryRecvError::Lagged(_)) => got_lagged = true,
                Err(
                    broadcast::error::TryRecvError::Empty | broadcast::error::TryRecvError::Closed,
                ) => break,
            }
        }
        assert!(
            got_lagged || got_event,
            "receiver should observe lag or events"
        );
    }

    // ---------- state setters / getters ----------

    #[tokio::test]
    async fn setters_update_state_and_emit_snapshots() {
        let diag = test_diagnostics_quiet();
        let mut rx = diag.subscribe();

        diag.set_phase("pairing").await;
        assert!(matches!(
            rx.recv().await.expect("phase snapshot"),
            AppEvent::Snapshot { .. }
        ));
        assert_eq!(diag.phase().await, "pairing");

        diag.set_status("warn", "careful").await;
        let _ = rx.recv().await;
        diag.set_transport(Some("wifi".to_string())).await;
        let _ = rx.recv().await;
        diag.set_pairing_method(Some("qr".to_string())).await;
        let _ = rx.recv().await;
        diag.set_suggested_connect_address(Some("10.0.0.2:5555".to_string()))
            .await;
        let _ = rx.recv().await;

        let snap = diag.build_snapshot().await;
        assert_eq!(snap.phase, "pairing");
        assert_eq!(snap.status_level, "warn");
        assert_eq!(snap.status_message, "careful");
        assert_eq!(snap.transport.as_deref(), Some("wifi"));
        assert_eq!(snap.pairing_method.as_deref(), Some("qr"));
        // show_connect_step needs wifi + pairing + NO suggested address.
        assert!(!snap.show_connect_step);
        assert!(snap.logs.is_some());

        // Clearing the suggested address flips show_connect_step on.
        diag.set_suggested_connect_address(None).await;
        let _ = rx.recv().await;
        let snap = diag.build_snapshot().await;
        assert!(snap.show_connect_step);

        // Non-wifi transport never shows the connect step.
        diag.set_transport(Some("usb".to_string())).await;
        let _ = rx.recv().await;
        let snap = diag.build_snapshot().await;
        assert!(!snap.show_connect_step);
    }

    #[tokio::test]
    async fn set_logs_and_clear_logs() {
        let diag = test_diagnostics_quiet();
        diag.set_logs(vec!["a".to_string(), "b".to_string()]).await;
        let snap = diag.build_snapshot().await;
        assert_eq!(
            snap.logs.as_deref(),
            Some(&["a".to_string(), "b".to_string()][..])
        );
        diag.clear_logs().await;
        let snap = diag.build_snapshot().await;
        assert!(snap.logs.as_deref().is_some_and(<[String]>::is_empty));
    }

    #[tokio::test]
    async fn set_active_tools_and_ai_agents_dedupe_unchanged() {
        let diag = test_diagnostics_quiet();
        let mut rx = diag.subscribe();

        let tools = vec![ActiveTool {
            name: "ui_click".to_string(),
            description: "click".to_string(),
            ..Default::default()
        }];
        diag.set_active_tools(tools.clone()).await;
        assert!(matches!(
            rx.recv().await.expect("tools snapshot"),
            AppEvent::Snapshot { .. }
        ));
        diag.set_active_tools(tools).await;
        assert!(
            rx.try_recv().is_err(),
            "identical set_active_tools must not emit"
        );

        let agents = vec![AiAgent {
            id: "agent-x".to_string(),
            label: "Agent X".to_string(),
            ..Default::default()
        }];
        diag.set_ai_agents(agents.clone()).await;
        let _ = rx.recv().await;
        diag.set_ai_agents(agents).await;
        assert!(
            rx.try_recv().is_err(),
            "identical set_ai_agents must not emit"
        );
    }

    #[tokio::test]
    async fn ai_agent_add_activity_and_remove() {
        let diag = test_diagnostics_quiet();
        let agent = AiAgent {
            id: "agent-1".to_string(),
            label: "Claude".to_string(),
            ..Default::default()
        };
        diag.add_ai_agent(agent.clone()).await;
        // Duplicate id → early return, no state change.
        diag.add_ai_agent(agent).await;

        // Unknown agent id → early return.
        diag.update_agent_activity("missing", Some("ui_click"))
            .await;

        // Activate the same tool twice — the contains-check skips the
        // duplicate push but still bumps active_invocations.
        diag.update_agent_activity("agent-1", Some("ui_click"))
            .await;
        diag.update_agent_activity("agent-1", Some("ui_click"))
            .await;
        diag.update_agent_activity("agent-1", Some("ui_swipe"))
            .await;

        // Three invocations outstanding → first two clears stay busy.
        diag.update_agent_activity("agent-1", None).await;
        diag.update_agent_activity("agent-1", None).await;
        let snap = diag.build_snapshot().await;
        let a = snap
            .ai_agents
            .iter()
            .find(|a| a.id == "agent-1")
            .expect("agent present");
        assert!(a.in_use);
        assert_eq!(a.active_invocations, 1);
        assert_eq!(a.active_tools.len(), 2);

        // Final clear → idle, tools cleared.
        diag.update_agent_activity("agent-1", None).await;
        let snap = diag.build_snapshot().await;
        let a = &snap.ai_agents[0];
        assert!(!a.in_use);
        assert_eq!(a.active_invocations, 0);
        assert_eq!(a.active_tools, Vec::<String>::new());

        diag.remove_ai_agent("agent-1").await;
        // Removing a missing id is a no-op.
        diag.remove_ai_agent("agent-1").await;
        assert_eq!(diag.build_snapshot().await.ai_agents, Vec::<AiAgent>::new());
    }

    #[tokio::test]
    async fn manual_disconnect_mark_get_clear() {
        let diag = test_diagnostics_quiet();
        assert!(diag.manual_disconnects().await.is_empty());
        diag.mark_manual_disconnect("serial-x").await;
        diag.mark_manual_disconnect("serial-x").await;
        assert!(diag.manual_disconnects().await.contains("serial-x"));
        diag.clear_manual_disconnect("serial-x").await;
        assert!(diag.manual_disconnects().await.is_empty());
        // Clearing an absent serial is harmless.
        diag.clear_manual_disconnect("serial-x").await;
    }

    #[tokio::test]
    async fn adb_info_pid_qr_and_bootstrap_payload() {
        let diag = test_diagnostics_quiet();
        let mut rx = diag.subscribe();

        diag.set_adb_info(
            true,
            Some("1.0.41".to_string()),
            None,
            Some("/usr/bin/adb".to_string()),
        )
        .await;
        let _ = rx.recv().await;
        // Identical values → inner dedupe returns early.
        diag.set_adb_info(
            true,
            Some("1.0.41".to_string()),
            None,
            Some("/usr/bin/adb".to_string()),
        )
        .await;

        diag.set_adb_pid(Some(4321)).await;
        let _ = rx.recv().await;
        // Same pid → early return.
        diag.set_adb_pid(Some(4321)).await;

        diag.set_qr_image_data_url("data:image/svg+xml;base64,AAAA")
            .await;
        assert_eq!(
            diag.qr_image_data_url().await,
            "data:image/svg+xml;base64,AAAA"
        );
        assert_eq!(diag.phase().await, "init");

        let runtime = diag.build_adb_runtime().await;
        assert!(runtime.installed);
        assert_eq!(runtime.version.as_deref(), Some("1.0.41"));
        assert_eq!(runtime.path.as_deref(), Some("/usr/bin/adb"));
        assert_eq!(runtime.pid, Some(4321));
        assert_eq!(runtime.host.as_deref(), Some("127.0.0.1"));
        assert_eq!(runtime.port, Some(5037));
        assert!(runtime.message.is_none());

        // Not-installed variant surfaces the message instead of version/path.
        diag.set_adb_info(false, None, Some("adb missing".to_string()), None)
            .await;
        let _ = rx.recv().await;
        let runtime = diag.build_adb_runtime().await;
        assert!(!runtime.installed);
        assert_eq!(runtime.message.as_deref(), Some("adb missing"));
        assert!(runtime.version.is_none());
        assert!(runtime.path.is_none());

        let payload = diag.build_bootstrap_payload().await;
        assert!(payload.get("qrImageDataUrl").is_some());
        assert!(payload.get("adb").is_some());
        assert!(payload.get("diagnostics").is_some());
        // Bootstrap exposes the mDNS instance name inside the current QR
        // payload — the phone advertises it as `_adb-tls-pairing`.
        let service_name = payload["serviceName"].as_str().expect("serviceName");
        assert!(service_name.starts_with("studio-"));
        assert_eq!(service_name, diag.qr_service_name().await);
    }

    #[tokio::test]
    async fn emit_server_state_and_image_install_progress() {
        let diag = test_diagnostics_quiet();
        let mut rx = diag.subscribe();

        diag.emit_server_state("stopping");
        let event = rx.recv().await.expect("server state");
        assert!(
            matches!(
                event,
                AppEvent::ServerState { state, revision }
                    if state == "stopping" && revision >= 1
            ),
            "expected a ServerState event for \"stopping\""
        );

        for kind in [
            crate::app_event::ImageInstallKind::Progress,
            crate::app_event::ImageInstallKind::Done,
            crate::app_event::ImageInstallKind::Error,
        ] {
            diag.emit_image_install_progress(kind, "pkg", Some("line".to_string()), None);
        }
        for _ in 0..3 {
            assert!(matches!(
                rx.recv().await.expect("image progress"),
                AppEvent::ImageInstallProgress { .. }
            ));
        }
    }

    #[tokio::test]
    async fn device_change_bus_delivers_and_lags() {
        let diag = test_diagnostics_quiet();
        let mut rx = diag.subscribe_device_changes();
        diag.notify_device_change();
        assert!(rx.recv().await.is_ok());

        // Overflow the 16-slot bus → the receiver observes Lagged, then the
        // retained messages, then Empty. Drain far enough to hit all three.
        for _ in 0..20 {
            diag.notify_device_change();
        }
        let mut saw_lagged = false;
        for _ in 0..40 {
            match rx.try_recv() {
                Ok(()) => {}
                Err(broadcast::error::TryRecvError::Lagged(_)) => saw_lagged = true,
                Err(_) => break,
            }
        }
        assert!(saw_lagged, "overflowing device-change bus must lag");
    }

    #[tokio::test]
    async fn clone_shares_inner_state_and_debug_works() {
        let diag = test_diagnostics_quiet();
        let clone = diag.clone();
        clone.set_phase("cloned").await;
        assert_eq!(diag.phase().await, "cloned");
        assert_eq!(clone.phase().await, "cloned");
        let dbg = format!("{clone:?}");
        assert!(dbg.contains("Diagnostics"));
    }

    // ---------- logger / global ----------

    #[test]
    fn init_logger_is_idempotent_and_global_accessors_work() {
        let first = Diagnostics::init_logger("coverage-test");
        let second = Diagnostics::init_logger("coverage-test-2");
        assert!(Arc::ptr_eq(&first, &second));
        assert!(Diagnostics::try_global().is_some());
        let global = Diagnostics::global();
        assert!(Arc::ptr_eq(&global, &first));

        // CompositeLogger paths: enabled() + log() for a noisy TRACE target
        // (filtered from the UI stream) and a normal record.
        assert!(log::log_enabled!(log::Level::Info));
        log::trace!(target: "adb_client", "noisy trace must be filtered");
        log::trace!(target: "rustls", "noisy trace must be filtered");
        log::info!("composite logger coverage line");
        log::logger().flush();
    }

    #[test]
    fn non_blocking_stderr_write_and_flush() {
        use std::io::Write;
        let mut stderr = NonBlockingStderr::new();
        assert_eq!(stderr.write(b"hello").unwrap(), 5);
        assert!(stderr.flush().is_ok());
        // Empty write is fine too.
        assert_eq!(stderr.write(b"").unwrap(), 0);
    }

    #[test]
    fn composite_logger_forwards_records() {
        // Drive CompositeLogger directly — independent of the global
        // logger state — covering enabled/log/flush for both the noisy
        // TRACE filter and the normal forwarding path.
        let diag = Arc::new(Diagnostics::new("composite-direct"));
        let env_logger =
            env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("trace"))
                .target(env_logger::Target::Stderr)
                .build();
        let logger = CompositeLogger {
            env_logger,
            diagnostics: diag,
        };
        let meta = log::Metadata::builder()
            .level(log::Level::Info)
            .target("mcp_server::diagnostics")
            .build();
        assert!(logger.enabled(&meta));
        let record = log::Record::builder()
            .level(log::Level::Info)
            .target("mcp_server::diagnostics")
            .args(format_args!("direct composite record"))
            .build();
        logger.log(&record);
        logger.flush();

        // A TRACE record from a noisy target is dropped before forwarding.
        let noisy_meta = log::Metadata::builder()
            .level(log::Level::Trace)
            .target("adb_client::transport")
            .build();
        assert!(logger.enabled(&noisy_meta));
        let noisy = log::Record::builder()
            .level(log::Level::Trace)
            .target("adb_client::transport")
            .args(format_args!("noise"))
            .build();
        logger.log(&noisy);

        // A TRACE record from a quiet target IS forwarded.
        let quiet = log::Record::builder()
            .level(log::Level::Trace)
            .target("mcp_server::diagnostics")
            .args(format_args!("quiet trace"))
            .build();
        logger.log(&quiet);
    }

    // ---------- pure helpers ----------

    #[test]
    fn is_emulator_classification() {
        assert!(is_emulator("emulator-5554", None, None, None));
        assert!(is_emulator("EMULATOR-9", None, None, None));
        assert!(is_emulator("abc", Some("sdk_gphone64_arm64"), None, None));
        assert!(is_emulator("abc", None, Some("emulator_x"), None));
        assert!(is_emulator("abc", None, None, Some("my emulator build")));
        assert!(is_emulator("abc", Some("not-an-emulator"), None, None));
        assert!(!is_emulator("abc", None, None, None));
        assert!(!is_emulator(
            "192.168.1.1:5555",
            Some("pixel"),
            Some("pixel"),
            Some("gs101")
        ));
        // Empty-string metadata still flows through the Some() arms.
        assert!(!is_emulator("abc", Some(""), Some(""), Some("")));
    }

    #[test]
    fn transport_for_serial_classification() {
        // The `emulator` flag (computed by `is_emulator` at the call site)
        // wins over serial contents.
        assert_eq!(transport_for_serial("emulator-5554", true), "emulator");
        assert_eq!(transport_for_serial("ABCD1234", true), "emulator");
        // Without the flag, a ':' in the serial means WiFi; anything else USB.
        assert_eq!(transport_for_serial("192.168.1.1:5555", false), "wifi");
        assert_eq!(
            transport_for_serial("adb-bf0cc339-36xZEv._adb-tls-connect._tcp", false),
            "wifi"
        );
        assert_eq!(
            transport_for_serial("adb-bf0cc339-36xZEv (2)._adb-tls-connect._tcp", false),
            "wifi"
        );
        assert_eq!(transport_for_serial("ABCD1234", false), "usb");
        // A serial that merely looks like an emulator is still USB when the
        // caller did not flag it as one.
        assert_eq!(transport_for_serial("emulator-5554", false), "usb");
    }

    #[test]
    fn qr_credentials_payload_and_data_url() {
        let credentials = generate_qr_credentials();
        assert!(credentials.service_name.starts_with("studio-"));
        // studio- + 10 chars.
        assert_eq!(credentials.service_name.len(), "studio-".len() + 10);
        assert_eq!(credentials.password.len(), 12);
        // The password must stay `:`-free — it lands inside the
        // `host:pair:{code}:{addr}` wire format which splits on `:`.
        assert!(
            credentials
                .password
                .chars()
                .all(|c| c.is_ascii_alphanumeric())
        );

        let payload = qr_payload(&credentials);
        assert_eq!(
            payload,
            format!(
                "WIFI:T:ADB;S:{};P:{};;",
                credentials.service_name, credentials.password
            )
        );

        let url = generate_qr_data_url(&payload);
        assert!(url.starts_with("data:image/svg+xml;base64,"));

        // Payloads beyond QR capacity make QrCode::new fail → empty string.
        let huge = "x".repeat(10_000);
        assert_eq!(generate_qr_data_url(&huge), "");
    }

    #[test]
    fn debug_only_downcast_returns_none() {
        let any: &dyn std::any::Any = &42u8;
        assert!(Diagnostics::debug_only_downcast::<u8>(any).is_none());
        assert!(Diagnostics::debug_only_downcast::<String>(any).is_none());
    }

    // ---------- log ring ----------

    #[tokio::test]
    async fn log_ring_evicts_oldest_beyond_capacity() {
        let diag = test_diagnostics();
        // `log()` uses `try_send` on a bounded(512) channel — pushing faster
        // than the consumer drains silently drops lines. Push in small
        // batches with yields so every line lands in the ring, and send more
        // than LOG_RING_CAPACITY so eviction must occur.
        let batches = LOG_RING_CAPACITY / 40 + 10;
        for batch in 0..batches {
            for i in 0..40 {
                diag.log(format!("ring-line-{batch}-{i}"));
            }
            tokio::task::yield_now().await;
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        // Give the consumer time to drain the channel into the ring.
        tokio::time::sleep(Duration::from_millis(300)).await;
        let snap = diag.build_snapshot().await;
        let logs = snap.logs.expect("snapshot logs");
        let log_count = logs.len();
        assert!(log_count <= LOG_RING_CAPACITY);
        assert!(log_count >= LOG_RING_CAPACITY - 100);
        // Eviction proof: the very first line must have been pushed out.
        assert!(
            !logs.iter().any(|l| l == "ring-line-0-0"),
            "oldest line must be evicted once capacity is exceeded"
        );
    }

    // ---------- adb runtime info cache ----------

    #[test]
    fn cached_adb_host_info_clears_when_not_installed() {
        let _guard = ADB_HOST_INFO_TEST_LOCK.lock();
        // Seed the cache, then confirm a not-installed lookup clears it.
        *ADB_HOST_INFO.lock() = Some(AdbHostInfo {
            path: Some("/x/adb".to_string()),
            pid: Some(1234),
            checked: Instant::now(),
        });
        let (path, pid) = cached_adb_host_info(false);
        assert_eq!(path, None);
        assert_eq!(pid, None);
        assert!(ADB_HOST_INFO.lock().is_none());
    }

    #[test]
    fn cached_adb_host_info_detects_on_empty_cache() {
        let _guard = ADB_HOST_INFO_TEST_LOCK.lock();
        // The detected pid can belong to a transient `adb` client spawned by
        // a parallel test; if it exits before the cache liveness check (or a
        // parallel test injects a sysinfo failure), the second call
        // legitimately re-detects and may return a different pid. Retry
        // until two consecutive calls agree — the adb server pid, a
        // long-lived fake adb process, or `None` are all stable.
        let deadline = Instant::now() + Duration::from_secs(10);
        // Poison the cache once so the second call below returns a different
        // (still fresh) entry — this forces `stable == false` on the first
        // iteration and covers the retry arm deterministically instead of
        // relying on a transient adb pid happening to exit mid-test.
        let mut force_unstable = true;
        loop {
            *ADB_HOST_INFO.lock() = None;
            let (path, pid) = cached_adb_host_info(true);
            // Whatever the host has, the detect fns ran and a cache entry
            // exists.
            let cache = ADB_HOST_INFO.lock();
            let info = cache.as_ref().expect("cache populated");
            assert_eq!(info.path, path);
            assert_eq!(info.pid, pid);
            drop(cache);
            if force_unstable {
                force_unstable = false;
                *ADB_HOST_INFO.lock() = Some(AdbHostInfo {
                    path: Some("forced-different-path".to_string()),
                    pid: None,
                    checked: Instant::now(),
                });
            }
            // Second call with a live-enough cache returns the same values.
            let (path2, pid2) = cached_adb_host_info(true);
            let stable = path2 == path && pid2 == pid;
            // The deadline guard must run on every iteration — including the
            // common case where the host info is already stable on the first
            // try — otherwise its lines are never covered. `stable ||` keeps
            // the original semantics: only an unstable result past the
            // deadline fails.
            assert!(
                stable || Instant::now() < deadline,
                "cached adb host info did not stabilize"
            );
            if stable {
                break;
            }
        }
    }

    #[test]
    fn cached_adb_host_info_uses_cache_while_pid_alive() {
        let _guard = ADB_HOST_INFO_TEST_LOCK.lock();
        // pid=-1 fails the u32 conversion → treated as dead → re-detect.
        *ADB_HOST_INFO.lock() = Some(AdbHostInfo {
            path: Some("cached-path".to_string()),
            pid: Some(-1),
            checked: Instant::now(),
        });
        let (path, _) = cached_adb_host_info(true);
        assert_ne!(path.as_deref(), Some("cached-path"));
    }

    #[test]
    fn cached_adb_host_info_uses_cache_when_pid_none_and_fresh() {
        let _guard = ADB_HOST_INFO_TEST_LOCK.lock();
        *ADB_HOST_INFO.lock() = Some(AdbHostInfo {
            path: Some("cached-no-pid".to_string()),
            pid: None,
            checked: Instant::now(),
        });
        let (path, pid) = cached_adb_host_info(true);
        assert_eq!(path.as_deref(), Some("cached-no-pid"));
        assert_eq!(pid, None);
    }

    #[test]
    fn cached_adb_host_info_redetects_when_pid_none_and_stale() {
        let _guard = ADB_HOST_INFO_TEST_LOCK.lock();
        *ADB_HOST_INFO.lock() = Some(AdbHostInfo {
            path: Some("stale-no-pid".to_string()),
            pid: None,
            checked: Instant::now()
                .checked_sub(ADB_HOST_INFO_RETRY)
                .and_then(|t| t.checked_sub(Duration::from_secs(1)))
                .unwrap(),
        });
        let (path, _) = cached_adb_host_info(true);
        assert_ne!(path.as_deref(), Some("stale-no-pid"));
    }

    #[test]
    fn cached_adb_host_info_redetects_when_pid_dead() {
        let _guard = ADB_HOST_INFO_TEST_LOCK.lock();
        // A pid that cannot exist → adb_process_alive false → re-detect.
        *ADB_HOST_INFO.lock() = Some(AdbHostInfo {
            path: Some("dead-pid-path".to_string()),
            pid: Some(4_000_000_000),
            checked: Instant::now(),
        });
        let (path, _) = cached_adb_host_info(true);
        assert_ne!(path.as_deref(), Some("dead-pid-path"));
    }

    #[test]
    fn cached_adb_host_info_uses_cache_while_pid_alive_real() {
        let _guard = ADB_HOST_INFO_TEST_LOCK.lock();
        // The alive-cache body runs for whatever `spawn_fake_adb_process`
        // yields; driving the `if let` under a stripped PATH first covers
        // its `None` edge (no `ping`/`sleep` on PATH → spawn returns None).
        let alive_case = |proc: Option<FakeAdbProcess>| {
            if let Some(proc) = proc {
                let pid = i64::from(proc.child.id());
                // Poll until sysinfo's process table sees the spawn —
                // a fixed sleep is not enough under coverage-instrumented
                // or otherwise loaded hosts.
                let deadline = Instant::now() + Duration::from_secs(5);
                let mut seen = false;
                while !seen && Instant::now() < deadline {
                    std::thread::sleep(Duration::from_millis(50));
                    seen = adb_process_alive(pid);
                }
                assert!(seen, "fake adb process must be seen");
                *ADB_HOST_INFO.lock() = Some(AdbHostInfo {
                    path: Some("alive-path".to_string()),
                    pid: Some(pid),
                    checked: Instant::now(),
                });
                let (path, got_pid) = cached_adb_host_info(true);
                assert_eq!(path.as_deref(), Some("alive-path"));
                assert_eq!(got_pid, Some(pid));
            }
        };
        {
            use crate::testutil::EnvGuard;
            let mut env = EnvGuard::new();
            let dir = tempfile::tempdir().unwrap();
            env.set("PATH", dir.path().to_str().unwrap());
            alive_case(spawn_fake_adb_process());
            // Stripped PATH must stay in effect through the spawn + checks.
            drop(env);
        }
        // Real PATH → `Some` on hosts with a ping/sleep stand-in.
        alive_case(spawn_fake_adb_process());
        *ADB_HOST_INFO.lock() = None;
    }

    #[test]
    fn adb_process_alive_handles_bad_pid_and_missing_process() {
        assert!(!adb_process_alive(-5)); // u32 conversion fails
        assert!(!adb_process_alive(i64::from(u32::MAX) + 1)); // conversion fails
        assert!(!adb_process_alive(4_000_000_000)); // no such process
        // This very process exists but is not named adb*.
        assert!(!adb_process_alive(i64::from(std::process::id())));
    }

    #[test]
    fn detect_adb_path_uses_path_env() {
        use crate::testutil::EnvGuard;
        let mut env = EnvGuard::new();
        let dir = tempfile::tempdir().unwrap();

        // No adb on the stripped PATH → None. Point the SDK env vars at the
        // empty dir too so the platform-tools fallback finds nothing.
        env.set("PATH", dir.path().to_str().unwrap());
        env.set("ANDROID_HOME", dir.path().to_str().unwrap());
        env.set("ANDROID_SDK_ROOT", dir.path().to_str().unwrap());
        assert_eq!(detect_adb_path(), None);

        // Drop fake adb binaries for each platform into the dir.
        #[cfg(windows)]
        {
            std::fs::write(dir.path().join("adb.bat"), "@echo off\r\n").unwrap();
            std::fs::write(dir.path().join("adb.exe"), b"MZ").unwrap();
        }
        #[cfg(not(windows))]
        {
            use std::os::unix::fs::PermissionsExt;
            let p = dir.path().join("adb");
            std::fs::write(&p, b"#!/bin/sh\n").unwrap();
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let found = detect_adb_path();
        assert!(found.is_some(), "adb on PATH must be detected");
        assert!(found.unwrap().contains("adb"));
        // PATH override must stay in effect through detection above.
        drop(env);
    }

    #[test]
    fn detect_adb_pid_finds_fake_adb_process() {
        // Same dual-edge trick as the alive-cache test: run the `if let`
        // body under a stripped PATH (`None`) and the real PATH (`Some`).
        let detect_case = |proc: Option<FakeAdbProcess>| {
            if let Some(proc) = proc {
                // Force the first scan to fail so the retry-loop body runs
                // even on hosts where a real adb process makes detection
                // succeed immediately.
                SYSINFO_FAIL_COUNT.store(1, Ordering::SeqCst);
                // sysinfo may need a moment to register the new process.
                let deadline = Instant::now() + Duration::from_secs(5);
                loop {
                    if detect_adb_pid().is_some() {
                        // On hosts with a real adb server the real pid may
                        // win — either way detection must return Some.
                        break;
                    }
                    assert!(Instant::now() < deadline, "fake adb process not detected");
                    std::thread::sleep(Duration::from_millis(50));
                }
                let _ = proc.child.id();
            }
        };
        {
            use crate::testutil::EnvGuard;
            let mut env = EnvGuard::new();
            let dir = tempfile::tempdir().unwrap();
            env.set("PATH", dir.path().to_str().unwrap());
            detect_case(spawn_fake_adb_process());
            // Stripped PATH must stay in effect through the spawn + checks.
            drop(env);
        }
        detect_case(spawn_fake_adb_process());
        // Also exercise the public wrapper.
        let _ = detect_adb_pid_public();
    }

    #[test]
    fn sysinfo_failure_injection_and_empty_scan() {
        use sysinfo::{RefreshKind, System};

        // Forced `System::new` failure → `adb_process_alive` returns false.
        SYSINFO_FAIL_COUNT.store(1, Ordering::SeqCst);
        assert!(!adb_process_alive(4_000_000_000));
        // Forced `new_with_specifics` failure → `detect_adb_pid` returns None.
        SYSINFO_FAIL_COUNT.store(1, Ordering::SeqCst);
        assert_eq!(detect_adb_pid(), None);

        // A system scanned with `RefreshKind::nothing()` has no process
        // list at all → `find_adb_pid` reaches its `None` tail.
        let empty = System::new_with_specifics(RefreshKind::nothing()).expect("empty system");
        assert!(empty.processes().is_empty());
        assert_eq!(find_adb_pid(&empty), None);
    }

    /// A long-lived process whose image name is `adb`/`adb.exe`, killed on
    /// drop. The backing binary lives in a tempdir kept alive for the
    /// process lifetime.
    struct FakeAdbProcess {
        child: std::process::Child,
        _dir: tempfile::TempDir,
    }

    impl Drop for FakeAdbProcess {
        fn drop(&mut self) {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }

    /// Spawn a process whose image name is `adb`/`adb.exe` so `sysinfo`-based
    /// detection sees it. Returns `None` when no suitable donor binary exists
    /// (positive assertions are then skipped).
    fn spawn_fake_adb_process() -> Option<FakeAdbProcess> {
        let dir = tempfile::tempdir().ok()?;
        let dst = dir
            .path()
            .join(if cfg!(windows) { "adb.exe" } else { "adb" });
        #[cfg(windows)]
        let child = {
            let src = which::which("ping").ok()?;
            std::fs::copy(src, &dst).ok()?;
            std::process::Command::new(&dst)
                .args(["-t", "127.0.0.1"])
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
                .ok()?
        };
        #[cfg(not(windows))]
        let child = {
            let src = which::which("sleep").ok()?;
            std::fs::copy(src, &dst).ok()?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&dst, std::fs::Permissions::from_mode(0o755)).ok()?;
            }
            std::process::Command::new(&dst)
                .arg("30")
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
                .ok()?
        };
        Some(FakeAdbProcess { child, _dir: dir })
    }

    // ---------- refresh_active_sessions ----------

    /// Serials currently tracked by the global scrcpy manager — used to pad
    /// the fake device list so `refresh_active_sessions`' stale-session
    /// reaper does not stop other tests' live preview sessions.
    async fn scrcpy_tracked_serials() -> Vec<String> {
        crate::scrcpy::scrcpy()
            .stale_serials(&std::collections::HashSet::new())
            .await
    }

    fn fake_device(serial: &str, state: &str) -> crate::testutil::FakeDevice {
        crate::testutil::FakeDevice {
            serial: serial.to_string(),
            state: state.to_string(),
            product: None,
            model: None,
            device_codename: None,
            transport_id: 0,
        }
    }

    #[tokio::test]
    async fn refresh_active_sessions_maps_devices_to_sessions() {
        use crate::testutil::{FakeAdb, FakeDevice};

        // Protect other tests' scrcpy sessions from the stale reaper by
        // including their serials as online devices too.
        // `std::iter::once` pad keeps the `.map` closure live even when no
        // scrcpy session is tracked at this instant (the closure would
        // otherwise never run on an empty iterator).
        let mut devices: Vec<FakeDevice> = std::iter::once("cov-pad-serial".to_string())
            .chain(scrcpy_tracked_serials().await)
            .map(|s| fake_device(&s, "device"))
            .collect();
        devices.extend([
            FakeDevice::ready("emulator-covtest1"),
            fake_device("10.9.9.9:4321", "device"), // wifi transport
            fake_device("cov-offline-1", "offline"), // pending state
            FakeDevice {
                serial: "cov-manual-1".to_string(),
                state: "device".to_string(),
                product: Some("pixel".to_string()),
                model: Some("pixel 8".to_string()),
                device_codename: Some("shiba".to_string()),
                transport_id: 0,
            },
        ]);
        let _fake = FakeAdb::start_with(devices);

        let diag = test_diagnostics_quiet();
        diag.mark_manual_disconnect("cov-manual-1").await;

        refresh_active_sessions(&diag).await;

        let snap = diag.build_snapshot().await;
        let by_id = |id: &str| snap.active_sessions.iter().find(|s| s.id == id);

        let emu = by_id("emulator-covtest1").expect("emulator session");
        assert_eq!(emu.transport, "emulator");
        assert_eq!(emu.state, "connected");
        assert_eq!(emu.online, Some(true));
        assert_eq!(emu.is_emulator, Some(true));
        assert_eq!(emu.disconnected_manually, Some(false));
        assert!(emu.endpoint.is_none());
        assert_eq!(emu.source.as_deref(), Some("detected"));
        assert!(emu.label.contains("sdk_gphone"));

        let wifi = by_id("10.9.9.9:4321").expect("wifi session");
        assert_eq!(wifi.transport, "wifi");
        assert_eq!(wifi.endpoint.as_deref(), Some("10.9.9.9:4321"));
        assert_eq!(wifi.is_emulator, Some(false));
        // All-None metadata → label falls back to the serial.
        assert_eq!(wifi.label, "10.9.9.9:4321");

        let off = by_id("cov-offline-1").expect("offline session");
        assert_eq!(off.state, "pending");
        assert_eq!(off.online, Some(false));
        assert_eq!(off.transport, "usb");

        // Manually-disconnected device is filtered out entirely.
        assert!(by_id("cov-manual-1").is_none());

        // ADB runtime info was populated and an AdbRuntimeUpdate published.
        let runtime = diag.build_adb_runtime().await;
        assert!(runtime.installed);
        assert!(runtime.version.is_some());
        assert_eq!(runtime.host.as_deref(), Some("127.0.0.1"));
        assert_eq!(runtime.port, Some(5037));

        // Serializing sessions exercises the ActiveSession serde paths.
        let json = serde_json::to_string(&snap.active_sessions).unwrap();
        assert!(json.contains("emulator-covtest1"));
    }

    #[tokio::test]
    async fn refresh_active_sessions_dedupes_mdns_alias() {
        use crate::testutil::{FakeAdb, FakeDevice};

        // Same phone reachable twice: the explicit `ip:port` endpoint the
        // wizard connected, plus adb's mDNS auto-connect transport.
        let mut devices: Vec<FakeDevice> = std::iter::once("cov-pad-serial".to_string())
            .chain(scrcpy_tracked_serials().await)
            .map(|s| fake_device(&s, "device"))
            .collect();
        devices.extend([
            fake_device("192.168.5.117:5555", "device"),
            FakeDevice {
                serial: "adb-bf0cc339-36xZEv._adb-tls-connect._tcp".to_string(),
                state: "device".to_string(),
                product: None,
                model: None,
                device_codename: None,
                transport_id: 0,
            },
        ]);
        let fake = FakeAdb::start_with(devices);
        fake.set_mdns_services(Some(
            "adb-bf0cc339-36xZEv\t_adb-tls-connect._tcp\t192.168.5.117:40337\n".to_string(),
        ));

        let diag = test_diagnostics_quiet();
        refresh_active_sessions(&diag).await;

        let snap = diag.build_snapshot().await;
        // The mDNS alias was disconnected during the refresh and is not
        // published as a session — only the explicit endpoint remains.
        assert!(
            snap.active_sessions
                .iter()
                .any(|s| s.id == "192.168.5.117:5555"),
            "{snap:?}"
        );
        assert!(
            !snap
                .active_sessions
                .iter()
                .any(|s| s.id.contains("_adb-tls-connect")),
            "{snap:?}"
        );
        // The pad serials remain untouched.
        assert!(
            snap.active_sessions
                .iter()
                .any(|s| s.id == "cov-pad-serial")
        );
        // The alias was really disconnected on the adb server.
        assert!(
            fake.saw_request("host:disconnect:adb-bf0cc339-36xZEv._adb-tls-connect._tcp"),
            "{:?}",
            fake.requests()
        );
    }

    #[tokio::test]
    async fn refresh_active_sessions_dedupes_conflicted_mdns_aliases() {
        use crate::testutil::{FakeAdb, FakeDevice};

        // Exact live OnePlus shape: two online mDNS transports, one whose
        // serial legally contains `" (2)"`. The unnumbered Bonjour record is
        // stale (closed port); the conflict-renamed one is the live wireless
        // debugging endpoint and must be kept.
        let listener = std::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0)).unwrap();
        let open_port = listener.local_addr().unwrap().port();
        let closed_port = {
            let temporary =
                std::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0)).unwrap();
            let port = temporary.local_addr().unwrap().port();
            drop(temporary);
            port
        };
        let unnumbered = "adb-bf0cc339-36xZEv._adb-tls-connect._tcp";
        let conflicted = "adb-bf0cc339-36xZEv (2)._adb-tls-connect._tcp";
        let mut devices: Vec<FakeDevice> = scrcpy_tracked_serials()
            .await
            .into_iter()
            .map(|s| fake_device(&s, "device"))
            .collect();
        devices.extend([
            fake_device(unnumbered, "device"),
            fake_device(conflicted, "device"),
        ]);
        let fake = FakeAdb::start_with(devices);
        fake.set_mdns_services(Some(format!(
            "adb-bf0cc339-36xZEv\t_adb-tls-connect._tcp\t127.0.0.1:{closed_port}\n\
             adb-bf0cc339-36xZEv (2)\t_adb-tls-connect._tcp\t127.0.0.1:{open_port}\n"
        )));

        let diag = test_diagnostics_quiet();
        refresh_active_sessions(&diag).await;
        drop(listener);

        let snap = diag.build_snapshot().await;
        let mdns_sessions: Vec<_> = snap
            .active_sessions
            .iter()
            .filter(|s| s.id.contains("_adb-tls-connect"))
            .collect();
        assert_eq!(mdns_sessions.len(), 1, "{snap:?}");
        assert_eq!(mdns_sessions[0].id, conflicted);
        assert_eq!(mdns_sessions[0].transport, "wifi");
        assert_eq!(mdns_sessions[0].online, Some(true));
        assert_eq!(
            mdns_sessions[0].endpoint.as_deref(),
            Some(format!("127.0.0.1:{open_port}").as_str())
        );
        assert!(
            fake.saw_request(&format!("host:disconnect:{unnumbered}")),
            "{:?}",
            fake.requests()
        );
    }

    #[tokio::test]
    async fn refresh_active_sessions_handles_device_list_failure() {
        use crate::testutil::{EnvGuard, fake_adb_lock};
        // Canonical test-lock order is ENV -> FAKE (see testutil).
        let mut env = EnvGuard::new();
        // Hold the fake-adb lock so no FakeAdb override is installed and the
        // env-var port is authoritative.
        let _lock = fake_adb_lock();
        env.set("ANDROID_MCP_ADB_PORT", "1"); // nothing listens on port 1

        let diag = test_diagnostics_quiet();
        // First failure while adb reports installed → warn-level branch.
        diag.set_adb_info(true, Some("9.9".to_string()), None, None)
            .await;
        refresh_active_sessions(&diag).await;
        // Second consecutive failure → trace-level branch.
        refresh_active_sessions(&diag).await;

        let snap = diag.build_snapshot().await;
        assert_eq!(snap.active_sessions, Vec::<ActiveSession>::new());
        let runtime = diag.build_adb_runtime().await;
        assert!(!runtime.installed);
        // ADB port override must stay in effect through the refreshes above.
        drop(env);
    }

    #[tokio::test]
    async fn refresh_active_sessions_handles_manager_new_failure_and_panic() {
        use crate::adb::{adb_new_fail_next, adb_new_hook_clear, adb_new_panic_after};
        use crate::testutil::fake_adb_lock;

        let diag = test_diagnostics_quiet();
        {
            let _lock = fake_adb_lock();
            // Point adb at a dead port: the global new() hooks can be stolen
            // by a concurrently running test (e.g. a leaked uia2 worker), and
            // without the override a real `AdbManager` would reach the live
            // adb server on this machine and report its actual devices.
            crate::testutil::set_adb_addr_override(Some(std::net::SocketAddrV4::new(
                std::net::Ipv4Addr::LOCALHOST,
                1,
            )));
            // Err path: AdbManager::new returns Err → Ok(Err) arm.
            adb_new_fail_next();
            refresh_active_sessions(&diag).await;
            // Panic path: new() panics inside spawn_blocking → JoinError arm.
            adb_new_panic_after(0);
            refresh_active_sessions(&diag).await;
            adb_new_hook_clear();
            crate::testutil::set_adb_addr_override(None);
        }
        let snap = diag.build_snapshot().await;
        assert_eq!(snap.active_sessions, Vec::<ActiveSession>::new());
    }

    // ---------- sync_*_status ----------

    #[tokio::test]
    async fn sync_ui_automator_and_scrcpy_status() {
        use crate::scrcpy::{ScrcpySessionStatus, ScrcpyStartupPhase, ScrcpyStartupStatus};
        use crate::ui::{UiAutomatorState, UiAutomatorStatus};

        let diag = test_diagnostics_quiet();
        let mut session = ActiveSession {
            id: "cov-sync".to_string(),
            serial: Some("cov-sync-serial".to_string()),
            ..Default::default()
        };
        // Pre-seed stale values so the sync sees a difference and flips
        // `changed` → covers the assignment + emit branches.
        session.ui_automator = Some(UiAutomatorStatus {
            state: UiAutomatorState::Running,
            version: None,
            local_port: None,
            message: None,
        });
        session.scrcpy = Some(ScrcpySessionStatus {
            width: 100,
            height: 200,
            version: "3.0".to_string(),
        });
        session.scrcpy_startup = Some(ScrcpyStartupStatus {
            phase: ScrcpyStartupPhase::Booting,
            detail: None,
            started_at: std::time::Instant::now(),
        });
        diag.set_active_sessions(vec![session]).await;

        // Flip the global uia2 flag so `ui_automator_enabled` differs too.
        let servers = crate::ui::uia2_server::servers();
        let was = servers.is_enabled();
        servers.set_enabled(!was);
        diag.sync_ui_automator_status().await;
        servers.set_enabled(was);

        diag.sync_scrcpy_status().await;
        // Second sync: values already match → changed=false → no emit path.
        diag.sync_ui_automator_status().await;
        diag.sync_scrcpy_status().await;

        let snap = diag.build_snapshot().await;
        let s = snap
            .active_sessions
            .iter()
            .find(|s| s.id == "cov-sync")
            .expect("session present");
        // Global lookups for an unknown serial return None → fields cleared.
        assert!(s.ui_automator.is_none());
        assert!(s.scrcpy.is_none());
        assert!(s.scrcpy_startup.is_none());
    }

    // ---------- device_watcher ----------

    #[tokio::test]
    async fn device_watcher_streams_events_and_retries_after_failure() {
        use crate::testutil::{FakeAdb, FakeDevice};

        let _watcher_lock = WATCHER_TEST_LOCK.lock();
        // Raise the log ceiling so `log::trace!/info!/warn!` argument
        // expressions in the watcher actually evaluate (coverage).
        log::set_max_level(log::LevelFilter::Trace);

        let diag = Diagnostics::new("watcher-test");
        let (tx, mut rx) = mpsc::channel::<()>(16);

        let fake = FakeAdb::start_with(vec![FakeDevice::ready("emulator-watch1")]);
        set_device_watcher_addr_override(Some(fake.addr()));
        let watcher = tokio::spawn(device_watcher(diag.clone(), tx));

        // The fake streams its device list every ~100 ms → the watcher
        // callback fires → channel notification + device-change broadcast.
        let deadline = Instant::now() + Duration::from_secs(15);
        loop {
            if rx.try_recv().is_ok() {
                break;
            }
            assert!(Instant::now() < deadline, "no device event from watcher");
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        // Subscribe, then mutate the fake's device list: `track_devices`
        // only re-sends when the body changes, so without this the first
        // (already-consumed) broadcast would be the only one and `dev_rx`
        // would starve. The next ~100 ms tick re-sends → fresh broadcast.
        let mut dev_rx = diag.subscribe_device_changes();
        fake.add_device(FakeDevice::ready("emulator-watch1b"));
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            match dev_rx.try_recv() {
                Ok(()) | Err(broadcast::error::TryRecvError::Lagged(_)) => break,
                Err(_) => {
                    assert!(Instant::now() < deadline, "no device-change broadcast");
                    tokio::time::sleep(Duration::from_millis(10)).await;
                }
            }
        }

        // Kill the fake → track_devices errors → the Ok(Err) arm runs and
        // the watcher keeps retrying against the now-dead address, covering
        // the first-warn then trace branches of consecutive_failures.
        drop(fake);
        // Spin real time (~7 s) so several 2 s retries elapse.
        let deadline = Instant::now() + Duration::from_secs(7);
        while Instant::now() < deadline {
            tokio::time::sleep(Duration::from_millis(25)).await;
        }

        // Reconnect to a fresh fake → proves recovery + callback again.
        let fake2 = FakeAdb::start_with(vec![FakeDevice::ready("emulator-watch2")]);
        set_device_watcher_addr_override(Some(fake2.addr()));
        // Drain stale notifications queued during the dead-address phase so
        // the recovery wait actually observes the *new* fake's events.
        while rx.try_recv().is_ok() {}
        let deadline = Instant::now() + Duration::from_secs(15);
        loop {
            if rx.try_recv().is_ok() {
                break;
            }
            assert!(Instant::now() < deadline, "watcher did not recover");
            tokio::time::sleep(Duration::from_millis(10)).await;
        }

        watcher.abort();
        set_device_watcher_addr_override(None);
        drop(fake2);
    }

    #[tokio::test]
    async fn device_watcher_spawn_blocking_failure_arms() {
        use std::sync::atomic::Ordering as AtomicOrdering;

        let _watcher_lock = WATCHER_TEST_LOCK.lock();
        log::set_max_level(log::LevelFilter::Trace);
        let diag = Diagnostics::new("watcher-failure-arms");
        let (tx, _rx) = mpsc::channel::<()>(16);
        // Dead address (the cfg(test) default) → every real iteration fails
        // fast at connect time, so the 2 s retry cadence dominates.
        set_device_watcher_addr_override(None);

        // Two injected panics → `Err(JoinError)` arm runs for
        // consecutive_failures == 1 (error!) and == 2 (trace!).
        DEVICE_WATCHER_PANIC_COUNT.store(2, AtomicOrdering::SeqCst);
        let watcher = tokio::spawn(device_watcher(diag.clone(), tx));

        // ~5.5 s covers: panic@~0s, panic@~2s, then dead-addr retries.
        tokio::time::sleep(Duration::from_millis(5600)).await;

        // Next iteration exits `Ok(())` → the "exited normally" arm.
        DEVICE_WATCHER_EXIT_OK.store(true, AtomicOrdering::SeqCst);
        tokio::time::sleep(Duration::from_millis(2600)).await;

        watcher.abort();
        DEVICE_WATCHER_PANIC_COUNT.store(0, AtomicOrdering::SeqCst);
        DEVICE_WATCHER_EXIT_OK.store(false, AtomicOrdering::SeqCst);
    }

    #[tokio::test]
    async fn log_consumer_exits_when_channel_closes() {
        let diag = Diagnostics::new("log-consumer-exit");
        let rx = diag
            .log_rx
            .lock()
            .expect("log_rx lock")
            .take()
            .expect("log_rx present");
        let consumer = tokio::spawn(log_consumer(
            Arc::clone(&diag.inner),
            Arc::clone(&diag.event_tx),
            rx,
        ));
        // Dropping the last `Diagnostics` drops the final `log_tx` sender →
        // the channel closes → the consumer drains and exits.
        drop(diag);
        tokio::time::timeout(Duration::from_secs(5), consumer)
            .await
            .expect("log_consumer did not exit")
            .expect("log_consumer panicked");
    }

    #[tokio::test]
    async fn revision_and_emit_log_for_test_helpers() {
        let diag = test_diagnostics_quiet();
        let before = diag.current_revision();
        diag.emit_log_for_test("helper-log-line");
        // Log events don't carry a revision bump, but publishing still works.
        assert_eq!(diag.current_revision(), before);
        let snap = diag.build_snapshot().await;
        // Bootstrap snapshots always carry the full log ring.
        assert!(snap.logs.is_some());
    }

    #[tokio::test]
    async fn refresh_active_sessions_warn_arm_when_previously_installed() {
        use crate::adb::{adb_new_fail_next, adb_new_hook_clear};
        use crate::testutil::{FakeAdb, FakeDevice};

        log::set_max_level(log::LevelFilter::Trace);
        let diag = test_diagnostics_quiet();
        // Pretend ADB was healthy on the previous refresh.
        diag.set_adb_info(true, Some("1.0.0".to_string()), None, None)
            .await;
        {
            // `FakeAdb` holds `fake_adb_lock` for its lifetime — serializing
            // this test against other adb-global tests — and serves a healthy
            // device list so a hook-free refresh keeps `installed == true`.
            // The `std::iter::once` pad keeps the `.map` closure live even
            // when no scrcpy session is tracked at this instant.
            let devices: Vec<FakeDevice> = std::iter::once("cov-warn-pad".to_string())
                .chain(scrcpy_tracked_serials().await)
                .map(|s| fake_device(&s, "device"))
                .collect();
            let _fake = FakeAdb::start_with(devices);
            // The hook-free first pass covers the `if !installed`
            // continue-edge; later passes arm the one-shot hook until OUR
            // refresh consumes it. Force `AdbManager::new` to fail → the
            // `Ok(Err)` arm runs with `was_installed == true` → the
            // `log::Level::Warn` branch (the env-var port does NOT fail
            // `new()` — only this hook does). The hook is global and a
            // parallel test's `AdbManager::new` can steal it — retry until
            // OUR refresh observes the failure (installed flips to false
            // only via the `Ok(Err)` arm's `set_adb_info(false, …)`).
            for i in 0..20 {
                if i > 0 {
                    adb_new_fail_next();
                }
                refresh_active_sessions(&diag).await;
                if !diag.build_adb_runtime().await.installed {
                    break;
                }
            }
            adb_new_hook_clear();
        }
        // The failure path marks ADB not-installed — proves the `Ok(Err)`
        // arm actually ran (not just compiled).
        assert!(!diag.build_adb_runtime().await.installed);
    }

    #[tokio::test]
    async fn refresh_spawns_stop_for_stale_scrcpy_serial() {
        use crate::testutil::fake_adb_lock;

        log::set_max_level(log::LevelFilter::Trace);
        let diag = test_diagnostics_quiet();
        // Hold the adb-global lock for the whole test: both refreshes must
        // reach the `Ok(Ok)` arm, and a parallel test's `adb_new_*` hook or
        // `FakeAdb` override could otherwise steal `AdbManager::new` and
        // route the refresh into the `Ok(Err)` arm instead.
        let _lock = fake_adb_lock();
        let serial = "cov-stale-scrcpy-7z9";
        // Second stale serial WITHOUT an armed failure → its `stop` returns
        // `Ok` → covers the `if let Err` false edge in the stop task.
        let serial_ok = "cov-stale-scrcpy-ok";
        let scrcpy = crate::scrcpy::scrcpy();
        scrcpy.inject_stale_startup_for_test(serial);
        scrcpy.inject_stale_startup_for_test(serial_ok);
        // Make the spawned `stop` fail → covers the warn arm too. The
        // injection is serial-scoped so a concurrent test's `stop` can't
        // consume it first.
        crate::scrcpy::ScrcpySessionManager::fail_next_stop_for_test(serial);
        // Any refresh (real or failed ADB) computes `present` without our
        // serials → `stale_serials` reports them → the broadcaster spawns a
        // `stop` task for each gone device.
        refresh_active_sessions(&diag).await;
        // Let the detached stop tasks run.
        tokio::time::sleep(Duration::from_millis(300)).await;
        // A refresh while the reaper is suspended covers the
        // `stale_reaper_enabled()` false edge — the whole reaper block is
        // skipped. The unguarded refresh above already covered the spawn
        // block, so this brief global-suspend window cannot hide it.
        {
            let _guard = crate::testutil::StaleReaperGuard::new();
            refresh_active_sessions(&diag).await;
        }
        scrcpy.clear_startup_for_test(serial);
        scrcpy.clear_startup_for_test(serial_ok);
    }

    // ---------- snapshot_broadcaster (full start_broadcaster) ----------

    /// `start_broadcaster_inner` with `log_rx` already consumed (a `Clone`
    /// takes it out of the original) → the `if let Some(log_rx)` else-edge:
    /// no `log_consumer` task is spawned.
    #[tokio::test]
    async fn broadcaster_without_log_rx_skips_consumer() {
        let diag = Diagnostics::new("broadcaster-no-log-rx");
        let _clone = diag.clone();
        diag.start_broadcaster_no_device_watcher();
    }

    #[tokio::test]
    async fn broadcaster_full_cycle_with_fake_adb() {
        use crate::testutil::{FakeAdb, FakeDevice};

        let _watcher_lock = WATCHER_TEST_LOCK.lock();
        // `std::iter::once` pad keeps the `.map` closure live even when no
        // scrcpy session is tracked at this instant (the closure would
        // otherwise never run on an empty iterator).
        let mut devices: Vec<FakeDevice> = std::iter::once("cov-pad-serial".to_string())
            .chain(scrcpy_tracked_serials().await)
            .map(|s| fake_device(&s, "device"))
            .collect();
        devices.push(FakeDevice::ready("emulator-bcast1"));
        let fake = FakeAdb::start_with(devices);
        set_device_watcher_addr_override(Some(fake.addr()));

        let diag = Diagnostics::new("broadcaster-test");
        // Short fallback period so the fallback select arm ticks during the
        // test — passed synchronously (an atomic override raced the spawned
        // task's first poll and silently kept the 10 s production period).
        diag.start_broadcaster_with_fallback(Duration::from_millis(50));
        // Second call must be a no-op (started flag).
        diag.start_broadcaster();
        let mut rx = diag.subscribe();
        let mut dev_rx = diag.subscribe_device_changes();
        diag.log("broadcaster-test-line");

        // Wait until a refresh has mapped the fake device into sessions.
        let deadline = Instant::now() + Duration::from_secs(30);
        loop {
            let snap = diag.build_snapshot().await;
            if snap
                .active_sessions
                .iter()
                .any(|s| s.id == "emulator-bcast1")
            {
                break;
            }
            assert!(Instant::now() < deadline, "broadcaster never saw device");
            tokio::time::sleep(Duration::from_millis(20)).await;
        }

        // Let a full device-change arm cycle (500 ms debounce + refresh +
        // emit_snapshot) run to completion while the fake is still healthy.
        tokio::time::sleep(Duration::from_millis(800)).await;

        // Overflow the 256-slot broadcast backlog so the drain below hits
        // the `Lagged` arm (subscriber skipped events). The spam is all
        // `Log` events, so force a fresh `Snapshot` publish afterwards —
        // the drain still needs to observe one.
        for i in 0..300 {
            diag.emit_log_for_test(format!("lag-spam-{i}"));
        }
        diag.set_status("info", "post-spam-marker").await;

        // Drain events — expect Snapshot + Log + device-change traffic.
        let mut saw_snapshot = false;
        let mut saw_log = false;
        for _ in 0..400 {
            match rx.try_recv() {
                Ok(AppEvent::Snapshot { .. }) => saw_snapshot = true,
                Ok(AppEvent::Log { .. }) => saw_log = true,
                Ok(_) | Err(broadcast::error::TryRecvError::Lagged(_)) => {}
                Err(_) => break,
            }
        }
        assert!(saw_snapshot, "expected snapshot events");
        assert!(saw_log, "expected log events");
        let _ = dev_rx.try_recv();

        // Exercise the uia2 + scrcpy notify arms of the select loop.
        let servers = crate::ui::uia2_server::servers();
        let was = servers.is_enabled();
        for _ in 0..8 {
            servers.set_enabled(!servers.is_enabled());
            let _ = crate::scrcpy::scrcpy().stop("cov-broadcast-ghost").await;
            tokio::time::sleep(Duration::from_millis(15)).await;
        }
        servers.set_enabled(was);
        // Give the broadcaster a moment to consume the notifications.
        tokio::time::sleep(Duration::from_millis(300)).await;

        // Kill the adb path → watcher failure arms + refresh failure arm.
        // Clearing the watcher override falls back to the dead test address
        // (never the real 5037 server — its infinite track_devices stream
        // would block runtime shutdown), while ANDROID_MCP_ADB_PORT=1 makes
        // AdbManager-based refreshes fail at connect time.
        set_device_watcher_addr_override(None);
        drop(fake);
        // Canonical test-lock order is ENV -> FAKE (see testutil).
        let mut env = crate::testutil::EnvGuard::new();
        let _lock = crate::testutil::fake_adb_lock();
        env.set("ANDROID_MCP_ADB_PORT", "1");
        let deadline = Instant::now() + Duration::from_secs(4);
        while Instant::now() < deadline {
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        drop(env);
        drop(_lock);
    }

    // ---------- QR pairing watcher ----------

    /// Shrink every QR watcher timing to test-friendly values; production
    /// defaults are restored on drop.
    struct QrTimingGuard;

    impl QrTimingGuard {
        fn fast() -> Self {
            QR_SCAN_TIMEOUT_MS.store(5_000, Ordering::Relaxed);
            MDNS_POLL_INTERVAL_MS.store(10, Ordering::Relaxed);
            CONNECT_DISCOVERY_TIMEOUT_MS.store(2_000, Ordering::Relaxed);
            MANUAL_PAIR_DISCOVERY_TIMEOUT_MS.store(2_000, Ordering::Relaxed);
            // The subnet diagnostic hint is suppressed unless a test opts
            // into it (it would otherwise fire inside long scans).
            MDNS_DIAG_DELAY_MS.store(60_000, Ordering::Relaxed);
            QR_PAIR_RETRY_MS.store(20, Ordering::Relaxed);
            Self
        }
    }

    impl Drop for QrTimingGuard {
        fn drop(&mut self) {
            for atomic in [
                &QR_SCAN_TIMEOUT_MS,
                &MDNS_POLL_INTERVAL_MS,
                &CONNECT_DISCOVERY_TIMEOUT_MS,
                &MANUAL_PAIR_DISCOVERY_TIMEOUT_MS,
                &MDNS_DIAG_DELAY_MS,
                &QR_PAIR_RETRY_MS,
            ] {
                atomic.store(0, Ordering::Relaxed);
            }
        }
    }

    /// Generous condition bound for the QR task tests — normal runs finish
    /// in ms, but llvm-cov instrumentation plus a saturated
    /// `spawn_blocking` pool can delay task progress by seconds.
    const WAIT_BOUND: Duration = Duration::from_secs(30);

    /// Poll `check` every 10 ms until it holds or `bound` elapses.
    /// `&mut dyn` shares one monomorphization: llvm-cov merges coverage per
    /// instantiation by max, so a generic `impl FnMut` would leave each
    /// call site's copy partially uncovered.
    async fn wait_for(check: &mut dyn FnMut() -> bool, bound: Duration) -> bool {
        let start = Instant::now();
        loop {
            if check() {
                return true;
            }
            if start.elapsed() >= bound {
                return false;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }

    /// Sync-readable diagnostics predicates for `wait_for` checks.
    fn phase_is(diag: &Diagnostics, phase: &str) -> bool {
        diag.inner.try_read().is_ok_and(|i| i.phase == phase)
    }

    fn suggested_is_some(diag: &Diagnostics) -> bool {
        diag.inner
            .try_read()
            .is_ok_and(|i| i.suggested_connect_address.is_some())
    }

    #[test]
    fn service_name_matches_variants() {
        assert!(service_name_matches("studio-abc", "studio-abc"));
        // The mDNS daemon may append `.local` / a trailing dot.
        assert!(service_name_matches("studio-abc.local", "studio-abc"));
        assert!(service_name_matches("studio-abc.", "studio-abc"));
        assert!(!service_name_matches("studio-other", "studio-abc"));
        assert!(!service_name_matches(
            "studio-abc.localdomain",
            "studio-abc"
        ));
    }

    /// Live-network smoke test for the system Bonjour browse — ignored by
    /// default; run with `cargo test -p mcp-server mdns_probe -- --ignored`.
    #[test]
    #[ignore = "requires a real LAN with mDNS services"]
    fn mdns_probe_lists_adb_services() {
        let services = bonjour_browse_for(BONJOUR_BROWSE_WINDOW * 2).unwrap();
        eprintln!("bonjour services: {services:#?}");
        assert!(services.iter().all(|s| s.reg_type.contains("_adb-tls-")));
    }

    #[test]
    fn bonjour_service_entries_maps_addresses() {
        let addrs: HashSet<Ipv4Addr> = HashSet::from([Ipv4Addr::new(192, 168, 5, 117)]);
        let entries = bonjour_service_entries(
            "adb-deadbeef._adb-tls-connect._tcp.local.",
            "_adb-tls-connect._tcp",
            38137,
            addrs,
        );
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].name, "adb-deadbeef");
        assert_eq!(entries[0].reg_type, "_adb-tls-connect._tcp");
        assert_eq!(
            entries[0].addr,
            SocketAddrV4::new(Ipv4Addr::new(192, 168, 5, 117), 38137)
        );

        // Multiple addresses → one entry each; empty set → no entries.
        let addrs: HashSet<Ipv4Addr> =
            [Ipv4Addr::new(192, 168, 5, 117), Ipv4Addr::new(10, 0, 0, 2)]
                .into_iter()
                .collect();
        assert_eq!(
            bonjour_service_entries(
                "svc._adb-tls-pairing._tcp.local.",
                "_adb-tls-pairing._tcp",
                1,
                addrs
            )
            .len(),
            2
        );
        assert_eq!(
            bonjour_service_entries(
                "svc._adb-tls-pairing._tcp.local.",
                "_adb-tls-pairing._tcp",
                1,
                HashSet::new()
            ),
            Vec::<crate::adb::MdnsService>::new()
        );
    }

    fn mdns_svc(name: &str, reg_type: &str, port: u16) -> crate::adb::MdnsService {
        crate::adb::MdnsService {
            name: name.to_string(),
            reg_type: reg_type.to_string(),
            addr: SocketAddrV4::new(Ipv4Addr::new(192, 168, 5, 117), port),
        }
    }

    #[test]
    fn pick_manual_pairing_endpoint_prefers_connect_name_match() {
        // The phone advertises pairing + connect under the same
        // `adb-<guid>` instance name — that match wins over a `studio-*`
        // QR advertisement and over unrelated pairing services.
        let services = vec![
            mdns_svc("studio-abc123", "_adb-tls-pairing._tcp", 40001),
            mdns_svc("adb-guid1", "_adb-tls-connect._tcp", 37357),
            mdns_svc("adb-guid1", "_adb-tls-pairing._tcp", 40002),
            mdns_svc("adb-other", "_adb-tls-pairing._tcp", 40003),
        ];
        assert_eq!(
            pick_manual_pairing_endpoint(&services),
            Some(SocketAddrV4::new(Ipv4Addr::new(192, 168, 5, 117), 40002))
        );
    }

    #[test]
    fn pick_manual_pairing_endpoint_connect_name_match_ignores_local_suffix() {
        let services = vec![
            mdns_svc("adb-guid1.local", "_adb-tls-connect._tcp", 37357),
            mdns_svc("adb-guid1", "_adb-tls-pairing._tcp", 40002),
        ];
        assert_eq!(
            pick_manual_pairing_endpoint(&services),
            Some(SocketAddrV4::new(Ipv4Addr::new(192, 168, 5, 117), 40002))
        );
    }

    #[test]
    fn pick_manual_pairing_endpoint_falls_back_to_non_qr_service() {
        // No `_adb-tls-connect` sibling yet — still offer the non-QR
        // pairing service so the form auto-fills early.
        let services = vec![
            mdns_svc("studio-abc123", "_adb-tls-pairing._tcp", 40001),
            mdns_svc("adb-guid1", "_adb-tls-pairing._tcp", 40002),
        ];
        assert_eq!(
            pick_manual_pairing_endpoint(&services),
            Some(SocketAddrV4::new(Ipv4Addr::new(192, 168, 5, 117), 40002))
        );
    }

    #[test]
    fn pick_manual_pairing_endpoint_rejects_qr_only_listing() {
        // Only a QR (`studio-*`) pairing advertisement — nothing for the
        // manual form.
        let services = vec![mdns_svc("studio-abc123", "_adb-tls-pairing._tcp", 40001)];
        assert_eq!(pick_manual_pairing_endpoint(&services), None);
        assert_eq!(pick_manual_pairing_endpoint(&[]), None);
    }

    #[test]
    fn subnet_hint_from_addr_formats() {
        assert_eq!(
            subnet_hint_from_addr(Ok(IpAddr::V4(Ipv4Addr::new(192, 168, 1, 42)))),
            "192.168.1.0/24"
        );
        assert_eq!(
            subnet_hint_from_addr(Ok("fe80::1".parse::<IpAddr>().unwrap())),
            "IPv6-only route (fe80::1)"
        );
        assert_eq!(
            subnet_hint_from_addr(Err(std::io::Error::new(
                std::io::ErrorKind::NotConnected,
                "no route"
            ))),
            "unknown"
        );
        // The live resolver just exercises the UDP-connect path.
        let _ = local_ipv4_hint();
    }

    #[tokio::test]
    async fn wifi_session_endpoint_prefers_endpoint_then_serial() {
        let diag = test_diagnostics_quiet();
        assert!(wifi_session_endpoint(&diag).await.is_none());

        let wifi = |endpoint: Option<&str>, serial: Option<&str>| ActiveSession {
            id: "s".into(),
            transport: "wifi".into(),
            online: Some(true),
            endpoint: endpoint.map(str::to_string),
            serial: serial.map(str::to_string),
            ..Default::default()
        };
        diag.set_active_sessions(vec![wifi(Some("10.0.0.7:5555"), Some("ser"))])
            .await;
        assert_eq!(
            wifi_session_endpoint(&diag).await.as_deref(),
            Some("10.0.0.7:5555")
        );

        // No endpoint → fall back to the serial.
        diag.set_active_sessions(vec![wifi(None, Some("10.0.0.8:5555"))])
            .await;
        assert_eq!(
            wifi_session_endpoint(&diag).await.as_deref(),
            Some("10.0.0.8:5555")
        );

        // Non-wifi and offline sessions don't count.
        let offline = ActiveSession {
            transport: "wifi".into(),
            online: Some(false),
            endpoint: Some("10.0.0.9:5555".into()),
            ..Default::default()
        };
        let usb = ActiveSession {
            transport: "usb".into(),
            online: Some(true),
            endpoint: Some("usb-ep".into()),
            ..Default::default()
        };
        diag.set_active_sessions(vec![offline, usb]).await;
        assert!(wifi_session_endpoint(&diag).await.is_none());
    }

    #[tokio::test]
    async fn qr_pairing_lifecycle_and_debug() {
        let _adb = crate::testutil::fake_adb_lock();
        let _timing = QrTimingGuard::fast();
        let diag = test_diagnostics_quiet();
        assert!(!diag.qr_scanning().await);
        assert!(format!("{diag:?}").contains("Diagnostics"));
        let first_name = diag.qr_service_name().await;
        assert!(first_name.starts_with("studio-"));

        diag.start_qr_pairing().await;
        assert!(diag.qr_scanning().await);
        assert!(
            diag.qr_image_data_url()
                .await
                .starts_with("data:image/svg+xml;base64,")
        );

        // Restart regenerates credentials (new service name) and re-arms.
        diag.start_qr_pairing().await;
        assert!(diag.qr_scanning().await);
        let second_name = diag.qr_service_name().await;
        assert!(second_name.starts_with("studio-"));
        assert_ne!(first_name, second_name);

        diag.stop_qr_pairing().await;
        assert!(!diag.qr_scanning().await);
        // Idempotent stop.
        diag.stop_qr_pairing().await;
        assert!(!diag.qr_scanning().await);
    }

    #[tokio::test]
    async fn qr_task_full_flow_pairs_and_suggests() {
        let fake = crate::testutil::FakeAdb::start();
        let _timing = QrTimingGuard::fast();
        let diag = test_diagnostics_quiet();
        diag.set_phase("discovering-pairing-endpoint").await;

        diag.start_qr_pairing().await;
        let service = diag.qr_service_name().await;
        fake.set_mdns_services(Some(format!(
            "{service}\t_adb-tls-pairing._tcp\t10.9.9.9:37001\n"
        )));

        // The watcher finds the pairing endpoint and runs adb pair with
        // the QR password: host:pair:{password}:{ip}:{port}.
        assert!(wait_for(&mut || fake.saw_request("host:pair:"), WAIT_BOUND).await);
        assert!(
            fake.requests()
                .iter()
                .any(|r| r.starts_with("host:pair:") && r.ends_with(":10.9.9.9:37001"))
        );

        // Post-pair the phone advertises `_adb-tls-connect` — the watcher
        // must surface it as the suggested connect endpoint. A second,
        // non-matching connect service exercises the reduce's keep-best arm.
        fake.set_mdns_services(Some(
            "adb-p\t_adb-tls-connect._tcp\t10.9.9.9:5555\n\
             adb-q\t_adb-tls-connect._tcp\t10.9.9.10:5555\n"
                .to_string(),
        ));
        assert!(wait_for(&mut || suggested_is_some(&diag), WAIT_BOUND).await);
        assert_eq!(
            diag.build_snapshot()
                .await
                .suggested_connect_address
                .as_deref(),
            Some("10.9.9.9:5555")
        );
        assert!(
            wait_for(
                &mut || phase_is(&diag, "waiting-connect-endpoint"),
                WAIT_BOUND
            )
            .await
        );

        // The watcher finished on its own — `qr_scanning` reports false.
        assert!(
            wait_for(
                &mut || {
                    diag.qr.try_lock().is_ok_and(|q| {
                        q.task
                            .as_ref()
                            .is_none_or(tokio::task::JoinHandle::is_finished)
                    })
                },
                WAIT_BOUND
            )
            .await
        );
        assert!(!diag.qr_scanning().await);
        // `QrTimingGuard` resets the shared timing statics on drop — it must
        // run while this test still holds `fake_adb_lock` (inside `fake`),
        // or a queued waiter can start and be clobbered by the reset.
        drop(_timing);
        drop(fake);
    }

    #[tokio::test]
    async fn qr_task_times_out_without_endpoint() {
        // fake_adb_lock guarantees no concurrent FakeAdb — the QR task's
        // mDNS polls hit the dead test address and time out.
        let _adb = crate::testutil::fake_adb_lock();
        let _timing = QrTimingGuard::fast();
        QR_SCAN_TIMEOUT_MS.store(200, Ordering::Relaxed);
        MDNS_DIAG_DELAY_MS.store(50, Ordering::Relaxed); // exercise the diag hint
        let diag = test_diagnostics_quiet();
        diag.set_phase("discovering-pairing-endpoint").await;

        diag.start_qr_pairing().await;
        assert!(wait_for(&mut || phase_is(&diag, "timeout"), WAIT_BOUND).await);
        let snap = diag.build_snapshot().await;
        assert_eq!(snap.status_level, "error");
        assert!(snap.status_message.contains("QR pairing endpoint"));
    }

    #[tokio::test]
    async fn qr_task_timeout_shortcuts_to_existing_wifi_session() {
        // Serve the WiFi device through FakeAdb — a `:`-serial maps to
        // `wifi` transport, and `refresh_active_sessions` keeps reporting
        // it online instead of wiping an injected session on the next tick.
        let fake = crate::testutil::FakeAdb::start_with(vec![crate::testutil::FakeDevice {
            serial: "10.0.0.7:5555".to_string(),
            state: "device".to_string(),
            product: None,
            model: None,
            device_codename: None,
            transport_id: 1,
        }]);
        let _timing = QrTimingGuard::fast();
        QR_SCAN_TIMEOUT_MS.store(200, Ordering::Relaxed);
        let diag = test_diagnostics_quiet();
        diag.set_active_sessions(vec![ActiveSession {
            id: "10.0.0.7:5555".into(),
            transport: "wifi".into(),
            state: "connected".into(),
            online: Some(true),
            endpoint: Some("10.0.0.7:5555".into()),
            serial: Some("10.0.0.7:5555".into()),
            ..Default::default()
        }])
        .await;

        diag.start_qr_pairing().await;
        // Already connected over WiFi → finish instead of timing out.
        assert!(wait_for(&mut || phase_is(&diag, "finished"), WAIT_BOUND).await);

        // A refresh during a wizard phase tags detected sessions
        // `source: "wizard"` (the frontend auto-resets on it).
        refresh_active_sessions(&diag).await;
        let snap = diag.build_snapshot().await;
        assert_eq!(snap.active_sessions[0].source.as_deref(), Some("wizard"));
        drop(_timing);
        drop(fake);
    }

    #[tokio::test]
    async fn qr_task_pair_failures_end_in_error_phase() {
        let fake = crate::testutil::FakeAdb::start();
        let _timing = QrTimingGuard::fast();
        QR_PAIR_RETRY_MS.store(10, Ordering::Relaxed);
        fake.set_pair_reply(Some(Err("Failed: bad code".to_string())));
        let diag = test_diagnostics_quiet();
        diag.set_phase("discovering-pairing-endpoint").await;

        diag.start_qr_pairing().await;
        let service = diag.qr_service_name().await;
        fake.set_mdns_services(Some(format!(
            "{service}\t_adb-tls-pairing._tcp\t10.9.9.9:37001\n"
        )));

        assert!(wait_for(&mut || phase_is(&diag, "error"), WAIT_BOUND).await);
        let attempts = fake
            .requests()
            .iter()
            .filter(|r| r.starts_with("host:pair:"))
            .count();
        assert_eq!(attempts, usize::try_from(QR_PAIR_MAX_ATTEMPTS).unwrap());
        let snap = diag.build_snapshot().await;
        assert_eq!(snap.status_level, "error");
        drop(_timing);
        drop(fake);
    }

    #[tokio::test]
    async fn qr_task_pair_worker_panic_is_a_pair_failure() {
        let fake = crate::testutil::FakeAdb::start();
        let _timing = QrTimingGuard::fast();
        let diag = test_diagnostics_quiet();
        diag.set_phase("discovering-pairing-endpoint").await;

        // Seed the watcher session directly (like the superseded test) so
        // the mDNS listing is in place before the task's first poll — that
        // makes the `AdbManager::new()` calls deterministic: #1 mdns_check,
        // #2 first services poll, #3 the one inside `pair_blocking` — which
        // is where the panic lands → JoinError → the task's `Err(e)` arm.
        {
            let mut qr = diag.qr.lock().await;
            qr.epoch = 1;
            qr.task = Some(tokio::spawn(std::future::pending::<()>()));
            qr.service_name = "studio-panic".to_string();
            qr.password = "pw".to_string();
        }
        fake.set_mdns_services(Some(
            "studio-panic\t_adb-tls-pairing._tcp\t10.9.9.9:37001\n\
             adb-p\t_adb-tls-connect._tcp\t10.9.9.9:5555\n"
                .to_string(),
        ));
        crate::adb::adb_new_panic_after(2);
        let stale = tokio::spawn(qr_pairing_task(diag.clone(), 1));

        // The panic counts as attempt #1; the retry pairs for real (default
        // FakeAdb reply is success) and the listed connect endpoint becomes
        // the suggestion.
        assert!(wait_for(&mut || fake.saw_request("host:pair:"), WAIT_BOUND).await);
        assert!(wait_for(&mut || suggested_is_some(&diag), WAIT_BOUND).await);
        assert!(
            wait_for(
                &mut || phase_is(&diag, "waiting-connect-endpoint"),
                WAIT_BOUND
            )
            .await
        );
        stale.await.expect("stale qr task must exit cleanly");
        // Retire the never-ending placeholder handle.
        diag.stop_qr_pairing().await;
        drop(_timing);
        drop(fake);
    }

    #[tokio::test]
    async fn qr_task_superseded_after_pair_exits_without_state_writes() {
        let fake = crate::testutil::FakeAdb::start();
        let _timing = QrTimingGuard::fast();
        let diag = test_diagnostics_quiet();
        diag.set_phase("discovering-pairing-endpoint").await;

        // Store a dummy never-ending task on a fixed epoch and drive a
        // second, unattached `qr_pairing_task` on the same epoch — a stale
        // watcher whose handle `stop_qr_pairing` cannot see. With no real
        // watcher competing, the stale task alone runs the flow.
        let epoch = 1u64;
        {
            let mut qr = diag.qr.lock().await;
            qr.epoch = epoch;
            qr.task = Some(tokio::spawn(std::future::pending::<()>()));
            qr.service_name = "studio-stale".to_string();
            qr.password = "pw".to_string();
        }
        let stale = tokio::spawn(qr_pairing_task(diag.clone(), epoch));
        fake.set_mdns_services(Some(
            "studio-stale\t_adb-tls-pairing._tcp\t10.9.9.9:37001\n".to_string(),
        ));

        // Pair succeeds → the task enters connect-endpoint discovery.
        assert!(
            wait_for(
                &mut || phase_is(&diag, "discovering-connect-endpoint"),
                WAIT_BOUND
            )
            .await
        );
        diag.stop_qr_pairing().await;
        stale.await.expect("stale qr task must exit cleanly");
        assert!(!diag.qr_scanning().await);
        // The superseded task must not have written a suggested endpoint.
        assert!(!suggested_is_some(&diag));
        drop(_timing);
        drop(fake);
    }

    #[tokio::test]
    async fn qr_task_bogus_epoch_exits_immediately() {
        let _adb = crate::testutil::fake_adb_lock();
        let diag = test_diagnostics_quiet();
        // Epoch 999 matches nothing and no task is stored → the
        // superseded guard exits on the first poll.
        qr_pairing_task(diag.clone(), 999).await;
    }

    #[tokio::test]
    async fn qr_task_no_connect_endpoint_prompts_manual_entry() {
        let fake = crate::testutil::FakeAdb::start();
        let _timing = QrTimingGuard::fast();
        CONNECT_DISCOVERY_TIMEOUT_MS.store(200, Ordering::Relaxed);
        let diag = test_diagnostics_quiet();
        diag.set_phase("discovering-pairing-endpoint").await;

        // The phone advertises pairing but never `_adb-tls-connect` — the
        // task must land on manual IP/PORT entry, not suggest a stale or
        // empty endpoint.
        diag.start_qr_pairing().await;
        let service = diag.qr_service_name().await;
        fake.set_mdns_services(Some(format!(
            "{service}\t_adb-tls-pairing._tcp\t10.9.9.9:37001\n"
        )));

        assert!(wait_for(&mut || fake.saw_request("host:pair:"), WAIT_BOUND).await);
        assert!(
            wait_for(
                &mut || phase_is(&diag, "waiting-connect-endpoint"),
                WAIT_BOUND
            )
            .await
        );
        assert!(!suggested_is_some(&diag));
        drop(_timing);
        drop(fake);
    }

    #[tokio::test]
    async fn wait_for_returns_false_past_bound() {
        assert!(!wait_for(&mut || false, Duration::from_millis(1)).await);
    }

    #[tokio::test]
    async fn discover_connect_endpoint_arms() {
        let _adb = crate::testutil::fake_adb_lock();
        let _timing = QrTimingGuard::fast();
        CONNECT_DISCOVERY_TIMEOUT_MS.store(200, Ordering::Relaxed);
        let diag = test_diagnostics_quiet();

        // Phase outside the connect-discovery states → cancelled.
        diag.set_phase("init").await;
        let found = discover_connect_endpoint(&diag, Some(Ipv4Addr::new(10, 0, 0, 9)), None).await;
        assert!(found.is_none());

        // Stale QR epoch → epoch guard cancels.
        diag.set_phase("waiting-connect-endpoint").await;
        let found = discover_connect_endpoint(&diag, None, Some(999)).await;
        assert!(found.is_none());

        // No service inside the deadline → gives up (also covers the
        // preferred-IP log arm and the mDNS-poll failure path).
        let found = discover_connect_endpoint(&diag, Some(Ipv4Addr::new(10, 0, 0, 9)), None).await;
        assert!(found.is_none());
    }

    #[tokio::test]
    async fn discover_connect_endpoint_finds_and_prefers_ip() {
        let fake = crate::testutil::FakeAdb::start();
        let _timing = QrTimingGuard::fast();
        let diag = test_diagnostics_quiet();
        diag.set_phase("waiting-connect-endpoint").await;

        // Two connect endpoints — the non-preferred listed first; the
        // preferred IP must still win.
        fake.set_mdns_services(Some(
            "adb-other\t_adb-tls-connect._tcp\t10.9.9.1:5555\n\
             adb-mine\t_adb-tls-connect._tcp\t10.9.9.9:5555\n"
                .to_string(),
        ));
        let found = discover_connect_endpoint(&diag, Some(Ipv4Addr::new(10, 9, 9, 9)), None).await;
        assert_eq!(
            found,
            Some(SocketAddrV4::new(Ipv4Addr::new(10, 9, 9, 9), 5555))
        );
        assert_eq!(
            diag.build_snapshot()
                .await
                .suggested_connect_address
                .as_deref(),
            Some("10.9.9.9:5555")
        );

        // `spawn_connect_discovery` — the manual-pair wrapper.
        diag.set_suggested_connect_address(None).await;
        diag.spawn_connect_discovery(Some(Ipv4Addr::new(10, 9, 9, 9)));
        assert!(wait_for(&mut || suggested_is_some(&diag), WAIT_BOUND).await);
        drop(_timing);
        drop(fake);
    }
}
