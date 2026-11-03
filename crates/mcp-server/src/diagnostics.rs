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
use std::sync::{
    Arc, Mutex as StdMutex, OnceLock,
    atomic::{AtomicBool, AtomicU64, Ordering},
};
use std::time::{Duration, Instant};
use tokio::sync::{Mutex, RwLock, broadcast, mpsc};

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
        active_sessions: inner.active_sessions.clone(),
        active_tools: inner.active_tools.clone(),
        ai_agents: inner.ai_agents.clone(),
        tool_progress: inner.tool_progress.clone(),
        ui_automator_enabled: inner.ui_automator_enabled,
    }
}

fn generate_qr_payload(_service_name: &str) -> String {
    let service_suffix: String = uuid::Uuid::new_v4()
        .to_string()
        .replace('-', "")
        .chars()
        .take(10)
        .collect();
    let password: String = (0..12)
        .map(|_| {
            char::from_u32(u32::from(b'!' + rand::random::<u8>() % 86))
                .expect("u8 value is always a valid Unicode scalar value")
        })
        .collect();
    format!("WIFI:T:ADB;S:studio-{service_suffix};P:{password};;")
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
    pub fn new(service_name: &str) -> Self {
        let (log_tx, log_rx) = mpsc::channel(LOG_CHANNEL_CAPACITY);
        let (event_tx, _) = broadcast::channel(APP_EVENT_CAPACITY);
        let (device_change_tx, _) = broadcast::channel(DEVICE_CHANGE_CAPACITY);
        let payload = generate_qr_payload(service_name);
        let qr = generate_qr_data_url(&payload);
        let inner = DiagnosticsInner {
            phase: String::from("init"),
            status_level: String::from("info"),
            status_message: String::from("Waiting for transport choice (USB/WiFi)."),
            transport: None,
            pairing_method: None,
            suggested_connect_address: None,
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
    #[expect(
        dead_code,
        reason = "only used to anchor the SAFETY comment explaining why broadcast senders are stored behind Arc"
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

    /// Try to get the global diagnostics, returning `None` if not initialized.
    pub fn try_global() -> Option<Arc<Self>> {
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
        self.start_broadcaster_inner(true);
    }

    /// Start the broadcaster without the ADB `track-devices` watcher.
    ///
    /// Used by tests where the `device_watcher`'s blocking `track_devices`
    /// call would prevent the test runtime from shutting down cleanly.
    /// In production, `start_broadcaster()` is used instead.
    #[cfg(test)]
    pub fn start_broadcaster_no_device_watcher(&self) {
        self.start_broadcaster_inner(false);
    }

    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "with_device_watcher bool selects between production path (track-devices watcher) and test path (no watcher) — two separate fns would duplicate ~20 lines"
    )]
    fn start_broadcaster_inner(&self, with_device_watcher: bool) {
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
        tokio::spawn(snapshot_broadcaster(diag, device_rx));
        if let Some(log_rx) = log_rx {
            let diag2 = self.clone();
            tokio::spawn(log_consumer(diag2, log_rx));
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
        let adb = self.build_adb_runtime().await;
        let snapshot = self.build_snapshot().await;
        serde_json::json!({
            "qrImageDataUrl": qr_image_data_url,
            "serviceName": "android-ui-mcp-server",
            "appVersion": env!("CARGO_PKG_VERSION"),
            "adb": adb,
            "diagnostics": snapshot,
        })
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

async fn log_consumer(diagnostics: Diagnostics, mut rx: mpsc::Receiver<String>) {
    // SAFETY: `_` lifetime elision on the params is intentional here;
    // this is an internal task helper.
    while let Some(line) = rx.recv().await {
        {
            let mut inner = diagnostics.inner.write().await;
            if inner.logs.len() >= LOG_RING_CAPACITY {
                inner.logs.pop_front();
            }
            inner.logs.push_back(line.clone());
        }
        diagnostics.publish(AppEvent::Log { line });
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
    } else if serial.contains(':') {
        "wifi"
    } else {
        "usb"
    }
}

/// Recompute which client sessions are active after the device list changes.
///
/// Spawns a blocking task to query adb devices, updates the snapshot, and
/// publishes a new revision on the event bus.
pub async fn refresh_active_sessions(diagnostics: &Diagnostics) {
    // SAFETY: `_` lifetime elision on `diagnostics: &Diagnostics` is
    // intentional here to keep the pub API intact.
    let manual = diagnostics.manual_disconnects.read().await.clone();
    let result = tokio::task::spawn_blocking(move || {
        let manager = AdbManager::new()?;
        // `list_devices()` success is the primary "ADB installed" signal;
        // `version()` can fail transiently even when the server is healthy.
        let (installed, version, devices) = match manager.list_devices() {
            Ok(devices) => {
                let (_, version, _) = manager.get_adb_info();
                (true, version, devices)
            }
            Err(e) => {
                log::warn!("[ADB] list_devices failed: {e}");
                let (installed, version, _) = manager.get_adb_info();
                (installed, version, Vec::new())
            }
        };
        let (adb_path, adb_pid) = cached_adb_host_info(installed);
        Ok::<_, String>((installed, version, devices, adb_path, adb_pid))
    })
    .await;

    match result {
        Ok(Ok((installed, version, devices, adb_path, adb_pid))) => {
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
                    let endpoint = if transport == "wifi" || d.serial.contains(':') {
                        Some(d.serial.clone())
                    } else {
                        None
                    };
                    ActiveSession {
                        id: d.serial.clone(),
                        transport,
                        state: if d.state == "device" {
                            "connected".to_string()
                        } else {
                            "pending".to_string()
                        },
                        source: Some(String::from("detected")),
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
            {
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
                use adb_client::server::ADBServer;
                let mut server = ADBServer::new(std::net::SocketAddrV4::new(
                    std::net::Ipv4Addr::LOCALHOST,
                    5037,
                ));
                server.track_devices(|_device| {
                    // Notify the broadcaster that the device list changed.
                    // Ignore send errors (broadcaster may have exited).
                    tracked.store(true, Ordering::Relaxed);
                    let _ = tx.try_send(());
                    diagnostics.notify_device_change();
                    Ok(())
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

/// Settle window after a `track-devices` notification: a booting emulator
/// fires several state transitions per second (offline → device), so
/// coalesce bursts into a single `refresh_active_sessions` run — same
/// pattern as the emulator cache broadcaster.
const DEVICE_REFRESH_DEBOUNCE: Duration = Duration::from_millis(500);

async fn snapshot_broadcaster(diagnostics: Diagnostics, mut device_rx: mpsc::Receiver<()>) {
    // SAFETY: `_` lifetime elision on the params is intentional here;
    // this is an internal task.
    // Fallback polling interval — refreshes metadata even if track-devices
    // is silent (e.g. device state changes without connect/disconnect).
    // 10s is sufficient since track-devices handles instant connect/disconnect.
    let mut fallback = tokio::time::interval(Duration::from_secs(10));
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

#[expect(
    clippy::fn_params_excessive_bools,
    reason = "installed bool gates the entire cache lookup: when ADB is not installed the cache is cleared and None is returned"
)]
fn cached_adb_host_info(installed: bool) -> (Option<String>, Option<i64>) {
    // SAFETY: `_` lifetime elision on the param is intentional here;
    // this is an internal helper.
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
    use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};
    let Ok(raw) = u32::try_from(pid) else {
        return false;
    };
    let pid = Pid::from_u32(raw);
    let Ok(mut sys) = System::new() else {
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
/// Checks `which::which("adb")` — finds `adb` in the system PATH
/// (Android SDK, platform-tools, etc.)
///
/// Returns the path as a string, or `None` if not found.
fn detect_adb_path() -> Option<String> {
    // SAFETY: `_` lifetime elision is intentional here; this is an
    // internal helper.
    if let Ok(path) = which::which("adb") {
        log::trace!("[ADB] binary found on PATH: {}", path.display());
        return Some(path.to_string_lossy().into_owned());
    }
    log::trace!("[ADB] no adb binary found on PATH");
    None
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
    use sysinfo::{ProcessRefreshKind, RefreshKind, System, UpdateKind};
    log::trace!("detect_adb_pid()");

    // Only the process list with names + executable paths is needed; skip
    // CPU/memory/disk/environ/cmd collection, which dominates scan cost.
    let Ok(sys) = System::new_with_specifics(
        RefreshKind::nothing()
            .with_processes(ProcessRefreshKind::nothing().with_exe(UpdateKind::OnlyIfNotSet)),
    ) else {
        return None;
    };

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
    use super::*;
    use crate::app_event::AppEvent;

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
        match event {
            AppEvent::Log { line } => assert_eq!(line, "hello from test"),
            other => panic!("expected Log, got {other:?}"),
        }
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
        match event {
            AppEvent::Snapshot { revision, .. } => assert_eq!(
                revision, 1,
                "non-revision events must not increment the revision counter"
            ),
            other => panic!("expected Snapshot, got {other:?}"),
        }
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
        // event — either way, it should not hang or panic.
        let mut got_lagged = false;
        let mut got_event = false;
        for _ in 0..10 {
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
}
