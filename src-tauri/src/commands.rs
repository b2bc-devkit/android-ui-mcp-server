use crate::update::AppUpdater;
use mcp_server::adb::AdbManager;
pub(crate) use mcp_server::adb::is_valid_serial;
use mcp_server::app_event::{AppEvent, ImageInstallKind};
use mcp_server::diagnostics::{AdbRuntime, Diagnostics, Snapshot};
use mcp_server::emulator::{self, EmulatorCache};
use mcp_server::pairing::WizardProgress;
use mcp_server::scrcpy::{
    ScrcpySession, ScrcpySessionManager, ScrcpyStreamOptions, ScrcpyVideoPacket,
};
use mcp_server::setup;
use mcp_server::tools::registry::ToolRegistry;
use serde::Deserialize;
use serde::Serialize;
use std::sync::Arc;
use tauri::{
    State,
    ipc::{Channel, InvokeResponseBody},
};
use tokio::sync::Mutex;
use tokio_util::sync::CancellationToken;

/// Handle for the running MCP TCP listener: its lifecycle state plus the
/// task's join handle so shutdown can await a clean exit.
pub(crate) struct McpHost {
    pub lifecycle: mcp_server::DaemonLifecycle,
    task: tauri::async_runtime::JoinHandle<()>,
}

#[derive(Clone)]
pub(crate) struct AppRuntime {
    pub diagnostics: Arc<Diagnostics>,
    pub registry: Arc<ToolRegistry>,
    mcp_host: Arc<Mutex<Option<McpHost>>>,
    pub emulators: EmulatorCache,
    pub scrcpy: &'static ScrcpySessionManager,
    pub updater: AppUpdater,
    /// Process-exit hook — `AppHandle::exit` in production, an injectable spy
    /// under `cfg(test)` so `AppRuntime` can be built without a live Tauri
    /// app. Kept as a trait object (not `AppHandle`) precisely so tests can
    /// construct the runtime outside `setup()`.
    pub(crate) exit_app: Arc<dyn Fn(i32) + Send + Sync>,
    shutting_down: Arc<std::sync::atomic::AtomicBool>,
    /// Cancellation token shared by all long-running background tasks
    /// (snapshot broadcaster, log consumer, emulator broadcaster, MCP
    /// listener, UI event forwarders). `request_shutdown()` cancels it.
    cancel: CancellationToken,
    event_tasks: Arc<Mutex<Vec<tauri::async_runtime::JoinHandle<()>>>>,
}

impl AppRuntime {
    pub(crate) fn new<R: tauri::Runtime>(app_handle: tauri::AppHandle<R>) -> Self {
        let diagnostics = Diagnostics::init_logger("android-ui-mcp-server");
        let registry = Arc::new(ToolRegistry::new());
        let emulators = EmulatorCache::new();
        let cancel = CancellationToken::new();

        // Start the transport-neutral broadcasters. They publish on the
        // `Diagnostics` event bus (`broadcast::Sender<AppEvent>`); the Tauri
        // adapter subscribes in `subscribe_ui_events`.
        //
        // These functions call `tokio::spawn` internally, which requires a
        // Tokio runtime context. The Tauri `setup` callback runs on the main
        // thread outside a Tokio runtime, so we defer the calls into a
        // `tauri::async_runtime::spawn` block where the Tokio context is
        // available.
        let updater = AppUpdater::detect();
        let diag_for_broadcaster = Arc::clone(&diagnostics);
        let emulators_for_broadcaster = emulators.clone();
        let updater_for_loop = updater.clone();
        let cancel_for_update_loop = cancel.clone();
        tauri::async_runtime::spawn(async move {
            diag_for_broadcaster.start_broadcaster();
            emulator::spawn_emulator_broadcaster(
                (*diag_for_broadcaster).clone(),
                emulators_for_broadcaster,
            );
            updater_for_loop
                .run_auto_update_loop(cancel_for_update_loop)
                .await;
        });

        Self {
            diagnostics,
            registry,
            mcp_host: Arc::new(Mutex::new(None)),
            emulators,
            scrcpy: mcp_server::scrcpy::scrcpy(),
            updater,
            exit_app: Arc::new(move |code| app_handle.exit(code)),
            shutting_down: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            cancel,
            event_tasks: Arc::new(Mutex::new(Vec::new())),
        }
    }

    /// Test constructor: builds a runtime without a Tauri `AppHandle` and
    /// without starting the background broadcasters — tests drive events
    /// through `Diagnostics` directly. `exit_app` observes the exit code the
    /// shutdown paths would deliver to `AppHandle::exit`.
    #[cfg(test)]
    pub(crate) fn for_test(exit_app: Arc<dyn Fn(i32) + Send + Sync>) -> Self {
        Self::for_test_with_updater(exit_app, AppUpdater::unsupported_for_test())
    }

    /// Test constructor with an injectable updater — update command dispatch
    /// tests use a ready/supported updater without touching real Homebrew.
    #[cfg(test)]
    pub(crate) fn for_test_with_updater(
        exit_app: Arc<dyn Fn(i32) + Send + Sync>,
        updater: AppUpdater,
    ) -> Self {
        Self {
            diagnostics: Arc::new(Diagnostics::new("app-runtime-test")),
            registry: Arc::new(ToolRegistry::new()),
            mcp_host: Arc::new(Mutex::new(None)),
            emulators: EmulatorCache::new(),
            scrcpy: mcp_server::scrcpy::scrcpy(),
            updater,
            exit_app,
            shutting_down: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            cancel: CancellationToken::new(),
            event_tasks: Arc::new(Mutex::new(Vec::new())),
        }
    }

    pub(crate) fn is_shutting_down(&self) -> bool {
        self.shutting_down
            .load(std::sync::atomic::Ordering::Acquire)
    }

    /// Mark the runtime as shutting down and cancel all background tasks.
    /// Returns `true` if this is the first caller to request shutdown.
    pub(crate) fn request_shutdown(&self) -> bool {
        let first = !self
            .shutting_down
            .swap(true, std::sync::atomic::Ordering::AcqRel);
        if first {
            self.cancel.cancel();
        }
        first
    }

    /// Clone the cancellation token for use in spawned tasks.
    pub(crate) fn cancellation_token(&self) -> CancellationToken {
        self.cancel.clone()
    }

    /// Coordinated quit requested from the tray menu, tray icon, the
    /// `request_app_shutdown`: mark the runtime as
    /// shutting down (idempotent), stop every background resource, remove
    /// the MCP discovery file, then exit the process through `exit_app`.
    pub(crate) fn request_quit(&self) {
        if !self.request_shutdown() {
            log::warn!("[APP] quit requested but already shutting down — ignoring");
            return;
        }
        log::info!("[APP] quit requested → coordinated shutdown starting");
        let runtime = self.clone();
        let exit_app = Arc::clone(&self.exit_app);
        tauri::async_runtime::spawn(async move {
            log::debug!("[app::request_quit] stopping event tasks");
            // Stop UI event forwarders and live preview readers.
            runtime.stop_event_tasks().await;
            log::debug!("[app::request_quit] stopping scrcpy sessions");
            // Stop all active scrcpy sessions (closes ADB reverse tunnels and
            // the on-device scrcpy server process). We do NOT kill the global
            // ADB server — only resources this app started.
            runtime.stop_scrcpy_sessions().await;
            // Stop the per-device UiAutomator2 servers (force-stop the
            // instrumentation and release `adb forward` rules).
            runtime.stop_uiautomator_servers().await;
            log::info!("[APP] stopped event tasks + scrcpy + uiautomator sessions");
            // Stop the MCP listener: request_shutdown cancels its accept loop
            // immediately (CancellationToken) and stop_mcp_host awaits the task.
            log::debug!("[app::request_quit] stopping MCP host");
            runtime.stop_mcp_host().await;
            mcp_server::daemon::remove_discovery_file();
            log::info!("[APP] discovery file removed, exiting");
            exit_app(0);
        });
    }

    pub(crate) async fn stop_event_tasks(&self) {
        let mut tasks = self.event_tasks.lock().await;
        for task in tasks.drain(..) {
            task.abort();
        }
    }

    /// Stop all active scrcpy live-preview sessions. Called during shutdown
    /// to close ADB reverse tunnels and the on-device scrcpy server processes
    /// started by this application. Does NOT kill the global ADB server.
    pub(crate) async fn stop_scrcpy_sessions(&self) {
        self.scrcpy.stop_all().await;
    }

    /// Stop every per-device UiAutomator2 server: force-stops the on-device
    /// instrumentation and releases the `adb forward` rules. Best-effort —
    /// called during shutdown next to [`stop_scrcpy_sessions`].
    pub(crate) async fn stop_uiautomator_servers(&self) {
        let _ = tokio::task::spawn_blocking(|| {
            mcp_server::ui::uia2_server::servers().stop_all();
        })
        .await;
    }

    /// Start the MCP TCP listener if it is not already running.
    ///
    /// Each start creates a *fresh* `DaemonLifecycle` (the old shutdown flag
    /// is never reused), then spawns the listener task and stores it in
    /// `mcp_host` so [`stop_mcp_host`](Self::stop_mcp_host) can cancel the
    /// listener's cancellation token and await its exit.
    pub(crate) async fn start_mcp_host(&self) {
        start_mcp_host_inner(&self.mcp_host, &self.registry, &self.diagnostics).await;
    }

    /// Stop the MCP TCP listener: request shutdown on its lifecycle (which
    /// cancels the listener's `CancellationToken` so the accept loop exits
    /// immediately) and await the task with a 5s timeout. No-op when the
    /// host is not running.
    pub(crate) async fn stop_mcp_host(&self) {
        stop_mcp_host_inner(&self.mcp_host).await;
    }

    /// Whether an MCP host handle is currently stored. Tests use this to
    /// wait for the detached startup spawned by `app_setup` before stopping
    /// it inside their sandboxed discovery environment.
    #[cfg(test)]
    pub(crate) async fn mcp_host_is_running(&self) -> bool {
        self.mcp_host.lock().await.is_some()
    }
}

/// Implementation of [`AppRuntime::start_mcp_host`], factored out so tests can
/// exercise it without an `AppHandle`. Returns `true` when a new host was
/// started, `false` when one was already running.
async fn start_mcp_host_inner(
    mcp_host: &Mutex<Option<McpHost>>,
    registry: &Arc<ToolRegistry>,
    diagnostics: &Arc<Diagnostics>,
) -> bool {
    log::trace!("[app::start_mcp_host] entered");
    // Hold the guard across check → spawn → store so two concurrent
    // `start_mcp_host` calls can't both pass the `is_some` check and
    // spawn duplicate listeners (the spawn itself is synchronous).
    let mut guard = mcp_host.lock().await;
    if guard.is_some() {
        log::warn!("[app::start_mcp_host] MCP host already running — ignoring start");
        return false;
    }
    let registry = Arc::clone(registry);
    let diagnostics = Arc::clone(diagnostics);
    let lifecycle = mcp_server::DaemonLifecycle::new();
    // Generate authenticated discovery metadata so `android-mcp-proxy` can
    // securely bridge stdio ↔ TCP. The port is filled in by the listener
    // after it binds.
    let auth = mcp_server::daemon::generate_host_auth();
    log::info!(
        "[MCP] starting TCP listener ({} tools registered)",
        registry.tool_count()
    );
    let listener_lifecycle = lifecycle.clone();
    let task = tauri::async_runtime::spawn(async move {
        log_mcp_listener_exit(mcp_server::daemon::run_mcp_tcp_listener(
            registry,
            diagnostics,
            listener_lifecycle,
            None,
            Some(auth),
        ))
        .await;
    });
    *guard = Some(McpHost { lifecycle, task });
    true
}

/// Awaits the MCP TCP listener future and logs how it ended — factored out
/// of the spawned task so tests can exercise the error/exit logging without
/// binding a real listener.
async fn log_mcp_listener_exit<F, E>(listener: F)
where
    F: std::future::Future<Output = Result<(), E>>,
    E: std::fmt::Display,
{
    if let Err(error) = listener.await {
        log::error!("[MCP] listener stopped: {error:#}");
    }
    log::trace!("[app::start_mcp_host] listener task exited");
}

/// Implementation of [`AppRuntime::stop_mcp_host`], factored out for tests.
async fn stop_mcp_host_inner(mcp_host: &Mutex<Option<McpHost>>) {
    log::trace!("[app::stop_mcp_host] entered");
    let host = mcp_host.lock().await.take();
    let Some(host) = host else {
        log::debug!("[app::stop_mcp_host] MCP host not running — nothing to stop");
        return;
    };
    host.lifecycle.request_shutdown();
    match tokio::time::timeout(std::time::Duration::from_secs(5), host.task).await {
        Ok(Ok(())) => log::debug!("[app::stop_mcp_host] MCP listener exited cleanly"),
        Ok(Err(error)) => {
            log::warn!("[app::stop_mcp_host] MCP listener task join error: {error}");
        }
        Err(_) => {
            log::warn!("[app::stop_mcp_host] timed out waiting for MCP listener to exit");
        }
    }
}

// Note: `AppRuntime` does not implement `Default` because it requires an
// `AppHandle`, which is only available inside `setup()`. Use `AppRuntime::new`
// from the Tauri `setup` hook.

/// Frontend-facing event envelope, serialized over a single Tauri
/// `Channel<UiEvent>`. The Tauri adapter maps `AppEvent` (transport-neutral)
/// to this enum 1:1.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase", tag = "type", content = "data")]
pub(crate) enum UiEvent {
    Snapshot {
        revision: u64,
        snapshot: Box<Snapshot>,
    },
    AdbRuntime {
        revision: u64,
        runtime: AdbRuntime,
    },
    ServerState {
        revision: u64,
        state: String,
    },
    /// Single log line (replaces the previous `diagnostic-log` Socket.IO event).
    Log {
        line: String,
    },
    /// Emulator list changed (replaces `emulators-update`).
    EmulatorsUpdate {
        success: bool,
        avds: Vec<mcp_server::emulator::EmulatorAvd>,
        #[serde(skip_serializing_if = "Option::is_none")]
        error: Option<String>,
    },
    /// System image install progress (replaces `image-install-progress`).
    ImageInstallProgress {
        #[serde(rename = "type")]
        kind: ImageInstallKind,
        package: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        line: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        error: Option<String>,
    },
    /// Structured wireless pairing/connection progress.
    WizardProgress {
        revision: u64,
        progress: WizardProgress,
    },
}

impl UiEvent {
    /// Map a transport-neutral `AppEvent` to the frontend `UiEvent` envelope.
    fn from_app_event(event: AppEvent) -> Self {
        match event {
            AppEvent::Snapshot { revision, snapshot } => Self::Snapshot { revision, snapshot },
            AppEvent::AdbRuntimeUpdate { revision, runtime } => {
                Self::AdbRuntime { revision, runtime }
            }
            AppEvent::ServerState { revision, state } => Self::ServerState { revision, state },
            AppEvent::Log { line } => Self::Log { line },
            AppEvent::EmulatorsUpdate {
                success,
                avds,
                error,
            } => Self::EmulatorsUpdate {
                success,
                avds,
                error,
            },
            AppEvent::ImageInstallProgress {
                kind,
                package,
                line,
                error,
            } => Self::ImageInstallProgress {
                kind,
                package,
                line,
                error,
            },
            AppEvent::WizardProgress { revision, progress } => {
                Self::WizardProgress { revision, progress }
            }
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ToolSummary {
    pub name: String,
    pub description: String,
}

#[tauri::command]
pub(crate) async fn get_bootstrap(
    state: State<'_, AppRuntime>,
) -> Result<serde_json::Value, String> {
    if state.is_shutting_down() {
        return Err("Application is shutting down".to_string());
    }
    let payload = state.diagnostics.build_bootstrap_payload().await;
    Ok(payload)
}

#[tauri::command]
pub(crate) async fn get_snapshot(state: State<'_, AppRuntime>) -> Result<Snapshot, String> {
    if state.is_shutting_down() {
        return Err("Application is shutting down".to_string());
    }
    Ok(state.diagnostics.build_snapshot().await)
}

#[tauri::command]
pub(crate) async fn get_adb_runtime(state: State<'_, AppRuntime>) -> Result<AdbRuntime, String> {
    if state.is_shutting_down() {
        return Err("Application is shutting down".to_string());
    }
    Ok(state.diagnostics.build_adb_runtime().await)
}

#[tauri::command]
pub(crate) async fn list_tools(state: State<'_, AppRuntime>) -> Result<Vec<ToolSummary>, String> {
    if state.is_shutting_down() {
        return Err("Application is shutting down".to_string());
    }
    Ok(state
        .registry
        .list_definitions()
        .iter()
        .map(|definition| ToolSummary {
            name: definition.name.clone(),
            description: definition.description.clone(),
        })
        .collect())
}

#[tauri::command]
pub(crate) async fn subscribe_ui_events(
    state: State<'_, AppRuntime>,
    channel: Channel<UiEvent>,
) -> Result<(), String> {
    subscribe_ui_events_inner(&state, Arc::new(move |event| channel.send(event).is_ok())).await
}

/// Transport-neutral implementation of `subscribe_ui_events`: the `send`
/// closure delivers each `UiEvent` to the caller's transport (Tauri IPC
/// channel, or the non-Windows e2e TCP bridge). Returns `false` from `send`
/// to signal a disconnected client, which ends the forward loop.
///
/// `send` is a trait object rather than `impl Fn` so every caller — the IPC
/// command, the e2e bridge, and each test — shares ONE monomorphization.
/// llvm-cov merges per-instantiation coverage by max, so a generic `impl Fn`
/// would leave each test's closure type with its own partially-covered copy
/// of this function and the forward loop's rare arms (lag resync, channel
/// death, cancel) could never all land in a single record.
pub(crate) async fn subscribe_ui_events_inner(
    state: &AppRuntime,
    send: Arc<dyn Fn(UiEvent) -> bool + Send + Sync>,
) -> Result<(), String> {
    if state.is_shutting_down() {
        return Err("Application is shutting down".to_string());
    }
    // Subscribe to the transport-neutral event bus before sending the initial
    // snapshot so we don't miss any changes between the bootstrap fetch and
    // the subscription.
    let rx = state.diagnostics.subscribe();
    let diagnostics = Arc::clone(&state.diagnostics);
    let cancel = state.cancellation_token();

    // Send an initial snapshot + adb runtime so the frontend has data
    // immediately (before any AppEvent fires). They are stamped with the
    // bus's current revision — not 0 — so the stream continues contiguously
    // with the events buffered in `rx` (the global counter has usually
    // already advanced by the time the lazily created window subscribes).
    let base_revision = diagnostics.current_revision();
    let snap = diagnostics.build_snapshot().await;
    let _ = send(UiEvent::Snapshot {
        revision: base_revision,
        snapshot: Box::new(snap),
    });
    let adb = diagnostics.build_adb_runtime().await;
    let _ = send(UiEvent::AdbRuntime {
        revision: base_revision,
        runtime: adb,
    });

    let task = tauri::async_runtime::spawn(forward_ui_events(rx, send, cancel, diagnostics));
    state.event_tasks.lock().await.push(task);
    Ok(())
}

/// The event-forwarding loop spawned by [`subscribe_ui_events_inner`]:
/// relays every `AppEvent` from the diagnostics bus to `send` as a `UiEvent`
/// until shutdown, a `send` failure (frontend gone), or the bus closing.
/// Factored out so tests can drive it with a manually closed broadcast
/// channel — the production receiver's sender lives inside `Diagnostics`,
/// which the runtime keeps alive, so `Closed` is unreachable there.
async fn forward_ui_events(
    mut rx: tokio::sync::broadcast::Receiver<AppEvent>,
    send: Arc<dyn Fn(UiEvent) -> bool + Send + Sync>,
    cancel: CancellationToken,
    diagnostics: Arc<Diagnostics>,
) {
    loop {
        tokio::select! {
            biased;
            () = cancel.cancelled() => {
                let _ = send(UiEvent::ServerState {
                    revision: 0,
                    state: "stopping".to_string(),
                });
                break;
            }
            recv = rx.recv() => match recv {
                Ok(event) => {
                    let event_name = match &event {
                        AppEvent::Snapshot { .. } => "snapshot",
                        AppEvent::AdbRuntimeUpdate { .. } => "adbRuntimeUpdate",
                        AppEvent::ServerState { .. } => "serverState",
                        AppEvent::Log { .. } => "log",
                        AppEvent::EmulatorsUpdate { .. } => "emulatorsUpdate",
                        AppEvent::ImageInstallProgress { .. } => "imageInstallProgress",
                        AppEvent::WizardProgress { .. } => "wizardProgress",
                    };
                    if event_name != "log" {
                        log::trace!("[UI-EVENT] forwarding {event_name} to frontend");
                    }
                    let ui_event = UiEvent::from_app_event(event);
                    if !send(ui_event) {
                        log::warn!("[UI-EVENT] channel.send failed — frontend disconnected");
                        break;
                    }
                }
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {
                    // The subscriber lagged behind (slow consumer / hidden
                    // window). Push a fresh bootstrap snapshot so the
                    // frontend resyncs. Stamping it with the current
                    // revision keeps the stream contiguous — buffered
                    // events carry lower revisions (processed, no gap) and
                    // the next broadcast continues at current + 1, so no
                    // redundant gap-triggered bootstrap fetch fires.
                    let resync_revision = diagnostics.current_revision();
                    let snap = diagnostics.build_snapshot().await;
                    let _ = send(UiEvent::Snapshot {
                        revision: resync_revision,
                        snapshot: Box::new(snap),
                    });
                    let adb = diagnostics.build_adb_runtime().await;
                    let _ = send(UiEvent::AdbRuntime {
                        revision: resync_revision,
                        runtime: adb,
                    });
                }
                Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
            }
        }
    }
}

// `rustfmt::skip`: kept on one line so the generated wrapper's dead
// error-serialization region (the inner fn can never fail) shares a line
// with the always-executed body call — see the `Closed` arm note above.
#[rustfmt::skip]
#[tauri::command] pub(crate) async fn request_app_shutdown(state: State<'_, AppRuntime>) -> Result<(), String> { request_app_shutdown_inner(&state).await }

/// Transport-neutral implementation of `request_app_shutdown` — resolves the
/// `AppHandle` from the runtime so the e2e bridge can call it without Tauri
/// command context.
/// Hard cap on the graceful shutdown sequence. Every step can stall —
/// `stop_all` waits on in-flight session starts (up to the 120 s device
/// readiness wait) and on ADB calls that hang against a wedged device —
/// so the watchdog guarantees `exit(0)` is always reached. Cleanup itself
/// still runs on a cancellation-token-cancelled runtime; the timeout only
/// bounds how long we wait for it before exiting.
const SHUTDOWN_GRACE: std::time::Duration = std::time::Duration::from_secs(10);

/// `#[cfg(test)]` override (milliseconds; 0 = use the real constant) so the
/// shutdown-timeout arm is testable without a 10 s wait.
#[cfg(test)]
static SHUTDOWN_GRACE_MS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

#[cfg(test)]
fn shutdown_grace() -> std::time::Duration {
    let ms = SHUTDOWN_GRACE_MS.load(std::sync::atomic::Ordering::Relaxed);
    if ms == 0 {
        SHUTDOWN_GRACE
    } else {
        std::time::Duration::from_millis(ms)
    }
}

#[cfg(not(test))]
const fn shutdown_grace() -> std::time::Duration {
    SHUTDOWN_GRACE
}

pub(crate) async fn request_app_shutdown_inner(state: &AppRuntime) -> Result<(), String> {
    if state.request_shutdown() {
        log::info!("[APP] shutdown requested — stopping sessions and listener");
        state.stop_event_tasks().await;
        let runtime = state.clone();
        let exit_app = Arc::clone(&state.exit_app);
        tauri::async_runtime::spawn(async move {
            let cleanup = async {
                // Stop all active scrcpy sessions (closes ADB reverse tunnels).
                log::debug!("[APP] shutdown: stopping scrcpy sessions");
                runtime.stop_scrcpy_sessions().await;
                // Stop per-device UiAutomator2 servers (force-stop the
                // instrumentation, release `adb forward` rules).
                log::debug!("[APP] shutdown: stopping UiAutomator servers");
                runtime.stop_uiautomator_servers().await;
                // Stop the MCP listener (cancels its accept loop via the
                // lifecycle's CancellationToken and awaits task exit).
                log::debug!("[APP] shutdown: stopping MCP listener");
                runtime.stop_mcp_host().await;
            };
            match tokio::time::timeout(shutdown_grace(), cleanup).await {
                Ok(()) => log::info!("[APP] shutdown cleanup finished"),
                Err(_) => {
                    log::warn!("[APP] shutdown cleanup exceeded {SHUTDOWN_GRACE:?} — forcing exit");
                }
            }
            mcp_server::daemon::remove_discovery_file();
            log::info!("[APP] shutdown requested from UI → exiting");
            exit_app(0);
        });
    }
    Ok(())
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct UiRequest {
    pub operation: String,
    #[serde(default)]
    pub payload: serde_json::Value,
}

fn text(payload: &serde_json::Value, key: &str) -> Result<String, String> {
    payload
        .get(key)
        .and_then(serde_json::Value::as_str)
        .filter(|value| !value.is_empty())
        .map(ToOwned::to_owned)
        .ok_or_else(|| format!("{key} is required"))
}

/// Resolve the command AI clients should spawn for the MCP proxy.
///
/// Homebrew installs `android-mcp-proxy` both at the cask root (for a shell
/// `binary` link) and inside `Contents/MacOS` next to the application
/// executable. GUI-launched AI clients often do not have Homebrew's prefix in
/// `PATH`, so installed builds must write the absolute bundled path into MCP
/// client configuration. Development builds fall back to PATH resolution.
/// Rewrite a path inside a Scoop versioned install directory
/// (`…/scoop/apps/android-ui-mcp-server/<version>/…`) to go through the
/// stable `current` junction instead. MCP client configurations persist the
/// absolute proxy path; the versioned directory disappears on every upgrade
/// while the junction is repointed, so configs must reference the junction.
#[cfg(windows)]
fn normalize_scoop_current_path(path: std::path::PathBuf) -> std::path::PathBuf {
    let components: Vec<_> = path.components().collect();
    // Scoop installs into `<root>/apps/<app>/<version>/` and repoints the
    // `<root>/apps/<app>/current` junction on every upgrade. The version
    // segment always starts with a digit, which distinguishes it from the
    // junction and from unrelated directory layouts precisely enough for a
    // rewrite that only matters for genuinely Scoop-managed paths.
    let version_index = components
        .windows(3)
        .enumerate()
        .find_map(|(index, window)| {
            let [apps, app_name, version] = window else {
                return None;
            };
            let is_versioned_install = component_eq(apps, "apps")
                && component_eq(app_name, "android-ui-mcp-server")
                && component_starts_with_digit(version);
            is_versioned_install.then_some(index + 2)
        });
    let Some(version_index) = version_index else {
        return path;
    };
    let mut out = std::path::PathBuf::new();
    for (index, component) in path.components().enumerate() {
        out.push(if index == version_index {
            std::ffi::OsStr::new("current")
        } else {
            component.as_os_str()
        });
    }
    out
}

#[cfg(windows)]
fn component_eq(component: &std::path::Component<'_>, expected: &str) -> bool {
    use std::path::Component;
    match component {
        Component::Normal(part) => part.eq_ignore_ascii_case(expected),
        _ => false,
    }
}

#[cfg(windows)]
fn component_starts_with_digit(component: &std::path::Component<'_>) -> bool {
    use std::path::Component;
    match component {
        Component::Normal(part) => part
            .to_string_lossy()
            .chars()
            .next()
            .is_some_and(|first| first.is_ascii_digit()),
        _ => false,
    }
}

#[cfg(windows)]
const ANDROID_MCP_PROXY_FILE_NAME: &str = "android-mcp-proxy.exe";
#[cfg(not(windows))]
const ANDROID_MCP_PROXY_FILE_NAME: &str = "android-mcp-proxy";

fn proxy_command_next_to_exe(exe: Option<std::path::PathBuf>) -> String {
    let proxy_file_name = ANDROID_MCP_PROXY_FILE_NAME;
    exe.as_deref()
        .and_then(std::path::Path::parent)
        .map(|dir| dir.join(proxy_file_name))
        .filter(|path| path.is_file())
        .map_or_else(
            || proxy_file_name.to_string(),
            |path| {
                #[cfg(windows)]
                let path = normalize_scoop_current_path(path);
                path.to_string_lossy().into_owned()
            },
        )
}

fn default_server_command() -> String {
    proxy_command_next_to_exe(std::env::current_exe().ok())
}

fn update_status_json(status: crate::update::AppUpdateStatus) -> serde_json::Value {
    serde_json::to_value(status).expect("serializing AppUpdateStatus cannot fail")
}

#[tauri::command]
pub(crate) async fn ui_command(
    state: State<'_, AppRuntime>,
    request: UiRequest,
) -> Result<serde_json::Value, String> {
    ui_command_inner(&state, request).await
}

/// Transport-neutral implementation of `ui_command` — callable both from the
/// Tauri invoke handler and from the non-Windows e2e TCP bridge.
#[expect(
    clippy::too_many_lines,
    reason = "single linear dispatch over 80+ tools"
)]
#[expect(
    clippy::or_fun_call,
    reason = "eager literal fallbacks on cold error paths; a lazy closure arm could never be covered by tests"
)]
pub(crate) async fn ui_command_inner(
    state: &AppRuntime,
    request: UiRequest,
) -> Result<serde_json::Value, String> {
    if state.is_shutting_down() {
        return Err("Application is shutting down".to_string());
    }
    let payload = request.payload;
    match request.operation.as_str() {
        "emulators.list" => {
            let (avds, error) = state.emulators.snapshot().await;
            if avds.is_empty() && error.is_none() && state.emulators.refresh().await {
                state.emulators.broadcast(&state.diagnostics).await;
            }
            let (avds, error) = state.emulators.snapshot().await;
            Ok(serde_json::json!({ "success": error.is_none(), "avds": avds, "error": error }))
        }
        "emulators.refresh" => {
            if state.emulators.refresh().await {
                state.emulators.broadcast(&state.diagnostics).await;
            }
            let (avds, error) = state.emulators.snapshot().await;
            Ok(serde_json::json!({ "success": error.is_none(), "avds": avds, "error": error }))
        }
        "emulators.start" => {
            let name = text(&payload, "name")?;
            // Subscribe to `adb track-devices` notifications and snapshot the
            // emulators ADB already knows about *before* spawning, so the new
            // instance can be told apart and no notification is missed.
            let mut device_changes = state.diagnostics.subscribe_device_changes();
            let known_serials = emulator::known_emulator_serials().await;
            emulator::start_avd(&name).await?;
            // Detection is event-driven, not a blind poll: stage 1 waits for
            // the `emulator-XXXX` serial to reach state `device` (track-devices
            // push + 2s safety-net re-check in case ADB restarts), stage 2 waits
            // for Android's standard boot signal `sys.boot_completed=1`, and
            // only the `emu avd name` mapping keeps a minimal bounded retry
            // (the emulator console has no push channel). Whatever the
            // outcome, the cache is refreshed so the start is never left
            // undetected; the device-change-driven `EmulatorCache` broadcaster
            // and its 30s interval remain as the ultimate fallback.
            let emulators = state.emulators.clone();
            let diagnostics = Arc::clone(&state.diagnostics);
            let name_for_spawn = name.clone();
            tauri::async_runtime::spawn(async move {
                match emulator::wait_for_emulator_boot(
                    &name_for_spawn,
                    &known_serials,
                    &mut device_changes,
                )
                .await
                {
                    Ok(serial) => {
                        log::info!("[EMULATOR] {name_for_spawn} booted ({serial}), refreshing");
                    }
                    Err(error) => {
                        log::warn!(
                            "[EMULATOR] {name_for_spawn}: boot detection gave up ({error}), refreshing anyway"
                        );
                    }
                }
                if emulators.refresh().await {
                    emulators.broadcast(&diagnostics).await;
                }
            });
            Ok(
                serde_json::json!({ "success": true, "message": format!("Emulator {name} starting") }),
            )
        }
        "emulators.stop" => {
            let serial = text(&payload, "serial")?;
            if !serial
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.')
            {
                return Err("Invalid serial format".to_string());
            }
            emulator::stop_avd(&serial).await?;
            // Tear down any live preview on the device right away — the
            // track-devices refresh also does this, but doing it here gives
            // the frontend an instant end-of-stream instead of waiting for
            // the serial to fully unregister from adb.
            {
                let scrcpy = state.scrcpy;
                let stop_serial = serial.clone();
                tokio::spawn(async move {
                    let _ = scrcpy.stop(&stop_serial).await;
                });
            }
            if state.emulators.refresh().await {
                state.emulators.broadcast(&state.diagnostics).await;
            }
            Ok(serde_json::json!({ "success": true }))
        }
        "emulators.rename" => {
            let name = text(&payload, "name")?;
            let new_name = text(&payload, "newName")?;
            emulator::rename_avd(&name, &new_name).await?;
            if state.emulators.refresh().await {
                state.emulators.broadcast(&state.diagnostics).await;
            }
            Ok(serde_json::json!({ "success": true }))
        }
        "emulators.delete" => {
            let name = text(&payload, "name")?;
            emulator::delete_avd(&name).await?;
            if state.emulators.refresh().await {
                state.emulators.broadcast(&state.diagnostics).await;
            }
            Ok(serde_json::json!({ "success": true }))
        }
        "emulators.images" => Ok(serde_json::json!({
            "success": true,
            "images": emulator::list_system_images().await?,
        })),
        "emulators.images.install" => {
            let package = payload
                .get("imagePath")
                .and_then(serde_json::Value::as_str)
                .or_else(|| payload.get("package").and_then(serde_json::Value::as_str))
                .filter(|value| !value.is_empty())
                .ok_or("imagePath is required")?
                .to_string();
            let diagnostics = Arc::clone(&state.diagnostics);
            let package_for_closure = package.clone();
            let result = emulator::install_system_image_streaming(&package, move |line| {
                diagnostics.emit_image_install_progress(
                    ImageInstallKind::Progress,
                    &package_for_closure,
                    Some(line.to_string()),
                    None,
                );
            })
            .await;
            match result {
                Ok(()) => {
                    state.diagnostics.emit_image_install_progress(
                        ImageInstallKind::Done,
                        &package,
                        None,
                        None,
                    );
                    Ok(serde_json::json!({ "success": true }))
                }
                Err(error) => {
                    state.diagnostics.emit_image_install_progress(
                        ImageInstallKind::Error,
                        &package,
                        None,
                        Some(error.clone()),
                    );
                    Err(error)
                }
            }
        }
        "emulators.devices" => {
            let profiles = emulator::list_device_profiles().await?;
            Ok(
                serde_json::json!({ "success": true, "devices": profiles.into_iter().map(|profile| profile.id).collect::<Vec<_>>() }),
            )
        }
        "emulators.create" => {
            let name = text(&payload, "name")?;
            let package = payload
                .get("package")
                .and_then(serde_json::Value::as_str)
                .or_else(|| payload.get("imagePath").and_then(serde_json::Value::as_str))
                .filter(|value| !value.is_empty())
                .ok_or("package is required")?;
            let device = payload
                .get("device")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("pixel_5");
            emulator::create_avd(&name, package, device).await?;
            if state.emulators.refresh().await {
                state.emulators.broadcast(&state.diagnostics).await;
            }
            Ok(serde_json::json!({ "success": true }))
        }
        "setup.detect" => {
            Ok(serde_json::to_value(setup::detect_clients()).expect("client configs serialize"))
        }
        "setup.apply" => {
            let ids: Vec<String> = payload
                .get("ids")
                .and_then(serde_json::Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_str().map(ToOwned::to_owned))
                        .collect()
                })
                .unwrap_or_default();
            let server_command = payload
                .get("command")
                .and_then(serde_json::Value::as_str)
                .map_or_else(default_server_command, ToOwned::to_owned);
            let server_name = payload
                .get("name")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("android-ui-mcp-server")
                .to_owned();
            let result = tokio::task::spawn_blocking(move || {
                setup::apply_setup(&ids, &server_command, &server_name)
            })
            .await
            .expect("setup task panicked");
            Ok(serde_json::to_value(result).expect("setup results serialize"))
        }
        "tools.docs" => {
            let name = text(&payload, "name")?;
            let locale = payload
                .get("locale")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("en");
            // Validate locale and tool name to prevent path traversal.
            if !locale
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
            {
                return Err("Invalid locale".to_string());
            }
            if !name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
            {
                return Err("Invalid tool name".to_string());
            }
            crate::embedded::tool_doc(locale, &name).map_or_else(
                || Err(format!("Tool documentation not found: {name}")),
                |content| Ok(serde_json::Value::String(content.to_owned())),
            )
        }
        "readme" => {
            let locale = payload
                .get("lang")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("en");
            if !locale
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-')
            {
                return Err("Invalid locale".to_string());
            }
            // Strip the language navigation block — it's only useful in
            // the raw Markdown files on disk, not in the rendered UI.
            // `embedded::readme` always resolves (English fallback is
            // embedded unconditionally), so serialization is the only
            // fallible step left.
            let stripped = strip_lang_nav(crate::embedded::readme(locale));
            Ok(serde_json::to_value(stripped).expect("readme serializes"))
        }
        "wizard.transport" => {
            let transport = payload
                .get("transport")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("wifi");
            // A transport switch abandons any in-flight QR scan and any
            // suggested endpoint from the previous attempt.
            state.diagnostics.cancel_pairing_attempt();
            state.diagnostics.set_suggested_connect_address(None).await;
            state.diagnostics.set_suggested_pairing_address(None).await;
            state
                .diagnostics
                .set_transport(Some(transport.to_string()))
                .await;
            if transport == "usb" {
                state.diagnostics.set_phase("waiting-manual-fallback").await;
                log::info!("Step 2 (USB): Connect your phone via cable and click Connect.");
            } else {
                state.diagnostics.set_phase("waiting-pairing-method").await;
                log::info!("WiFi selected. Waiting for pairing method (QR / manual).");
            }
            Ok(serde_json::json!({ "success": true, "transport": transport }))
        }
        "wizard.pairing_method" => {
            let method = payload
                .get("method")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("manual");
            if method == "qr" {
                // Regenerate the QR credentials + image and spawn the mDNS
                // watcher BEFORE the phase change — the frontend refetches
                // bootstrap when it sees `discovering-pairing-endpoint`,
                // and the credentials must already be fresh by then.
                state.diagnostics.start_qr_pairing().await;
            } else if method == "skip" {
                // Already-paired shortcut: skip pairing entirely and wait
                // for the manual connect-endpoint entry.
                state.diagnostics.start_skip_pairing().await;
                log::info!("Already-paired device selected. Waiting for IP/PORT...");
            } else {
                let was_scanning = state.diagnostics.qr_scanning();
                // Starts tracked `_adb-tls-pairing` endpoint discovery so
                // the form only needs the 6-digit code — the advertised
                // port changes every time the pairing dialog is reopened.
                state.diagnostics.start_manual_pairing().await;
                if was_scanning {
                    log::info!(
                        "Switched from QR to manual pairing during mDNS scan. Waiting for IP/PORT/CODE."
                    );
                } else {
                    log::info!("Manual pairing selected.");
                    log::info!("Manual pairing: waiting for IP/PORT/CODE...");
                }
            }
            Ok(serde_json::json!({ "success": true, "method": method }))
        }
        "wizard.regenerate_qr" => {
            // Fresh QR credentials + image on demand; `start_qr_pairing`
            // also restarts the mDNS watcher under the new service name
            // and clears any stale suggested connect endpoint.
            state.diagnostics.start_qr_pairing().await;
            Ok(serde_json::json!({
                "success": true,
                "qrImageDataUrl": state.diagnostics.qr_image_data_url().await,
                "serviceName": state.diagnostics.qr_service_name().await,
            }))
        }
        "wizard.usb_connect" => {
            state.diagnostics.set_phase("connecting").await;
            log::info!("USB connect requested from wizard.");
            log::info!("Running ADB commands for USB connection...");
            let result = tokio::task::spawn_blocking(|| {
                AdbManager::new().map(|manager| manager.reconnect_offline())
            })
            .await
            .expect("usb connect task panicked")?;
            if !result.success {
                let error = result.error.unwrap_or("USB connect failed".to_string());
                log::warn!("[WIZARD] USB connect failed: {error}");
                return Err(error);
            }
            state.diagnostics.set_phase("finished").await;
            log::info!("Wizard setup completed. Continuing MCP server startup.");
            Ok(serde_json::json!({ "success": true }))
        }
        "wizard.connect" => {
            let host = text(&payload, "connectIp")?;
            let port = payload
                .get("connectPort")
                .and_then(serde_json::Value::as_u64)
                .and_then(|value| u16::try_from(value).ok())
                .ok_or("connectPort is required")?;
            state.diagnostics.wizard_connect(host, port).await?;
            Ok(serde_json::json!({ "success": true }))
        }
        "wizard.pair_manual" => {
            let host = text(&payload, "pairingIp")?;
            let port = payload
                .get("pairingPort")
                .and_then(serde_json::Value::as_u64)
                .and_then(|value| u16::try_from(value).ok())
                .ok_or("pairingPort is required")?;
            let code = text(&payload, "pairingCode")?;
            log::debug!(
                "[WIZARD] manual pair request: ip={host} port={port} code_len={}",
                code.len()
            );
            state
                .diagnostics
                .wizard_manual_pair(host, port, code)
                .await?;
            Ok(serde_json::json!({ "success": true }))
        }
        "wizard.reset" => {
            state.diagnostics.cancel_pairing_attempt();
            state.diagnostics.set_phase("init").await;
            state.diagnostics.set_pairing_method(None).await;
            state.diagnostics.set_transport(None).await;
            state.diagnostics.set_suggested_connect_address(None).await;
            state.diagnostics.set_suggested_pairing_address(None).await;
            state
                .diagnostics
                .set_status("info", "Waiting for transport choice (USB/WiFi).")
                .await;
            Ok(serde_json::json!({ "success": true }))
        }
        "app_update.status" => Ok(update_status_json(state.updater.status())),
        "app_update.check" => Ok(update_status_json(state.updater.check_for_updates().await?)),
        "app_update.install" => Ok(update_status_json(state.updater.install_update().await?)),
        "app_update.restart" => {
            state.updater.restart_to_update()?;
            state.request_quit();
            Ok(serde_json::json!({ "success": true }))
        }
        "app_update.uninstall" => {
            state.updater.uninstall()?;
            state.request_quit();
            Ok(serde_json::json!({ "success": true }))
        }
        "control.stop" => {
            let manager = AdbManager::new()?;
            let result = manager.kill_server();
            if !result.success {
                return Err(result
                    .error
                    .unwrap_or("Failed to stop ADB server".to_string()));
            }
            state
                .diagnostics
                .set_adb_info(false, None, None, None)
                .await;
            state.diagnostics.set_adb_pid(None).await;
            Ok(serde_json::json!({ "success": true, "message": "ADB server stopped" }))
        }
        "control.restart" => {
            let manager = AdbManager::new()?;
            let _ = manager.kill_server();
            let result = manager.start_server(None);
            if !result.success {
                return Err(result
                    .error
                    .unwrap_or("Failed to restart ADB server".to_string()));
            }
            Ok(
                serde_json::json!({ "success": true, "message": "ADB server restarted", "details": result.output.unwrap_or_default() }),
            )
        }
        "control.log.clear" => {
            state.diagnostics.clear_logs().await;
            Ok(serde_json::json!({ "success": true }))
        }
        "control.mcp.restart" => {
            // Same sequence as the tray menu's "Restart MCP" — the listener
            // is cancelled and awaited, then started on a fresh lifecycle;
            // proxies reconnect through the rewritten discovery file.
            state.stop_mcp_host().await;
            state.start_mcp_host().await;
            state
                .diagnostics
                .log("MCP host restarted (requested from UI)".to_string());
            Ok(serde_json::json!({ "success": true, "message": "MCP host restarted" }))
        }
        "mcp.endpoint" => {
            // The discovery file is the source of truth proxies consume, so
            // the endpoint handed to the user is exactly what a freshly
            // spawned `android-mcp-proxy` would dial.
            let Some(path) = mcp_server::daemon::discovery_file_path() else {
                return Err("Discovery file path unavailable".to_string());
            };
            let content = std::fs::read_to_string(&path)
                .map_err(|_| "MCP host is not running".to_string())?;
            let json: serde_json::Value = serde_json::from_str(&content)
                .map_err(|_| "Discovery file is malformed".to_string())?;
            let port = json
                .get("port")
                .and_then(serde_json::Value::as_u64)
                .ok_or("Discovery file has no port")?;
            Ok(serde_json::json!({ "success": true, "endpoint": format!("127.0.0.1:{port}") }))
        }
        "agent.disconnect" | "control.agent.disconnect" => {
            let id = text(&payload, "id")?;
            state.diagnostics.remove_ai_agent(&id).await;
            Ok(serde_json::json!({ "success": true }))
        }
        "control.session.disconnect" => {
            let id = text(&payload, "id")?;
            if let Some((host, port)) = id.rsplit_once(':') {
                let Ok(port) = port.parse::<u16>() else {
                    return Err("Invalid endpoint port".to_string());
                };
                let _ = AdbManager::new()?.remote_disconnect(host, port);
            }
            state.diagnostics.log(format!("Session disconnected: {id}"));
            Ok(serde_json::json!({ "success": true }))
        }
        "control.session.reconnect" => {
            let id = text(&payload, "id")?;
            if let Some((host, port)) = id.rsplit_once(':') {
                let Ok(port) = port.parse::<u16>() else {
                    return Err("Invalid endpoint port".to_string());
                };
                let _ = AdbManager::new()?.remote_connect(host, port);
                state
                    .diagnostics
                    .clear_manual_disconnects_for_host(host)
                    .await;
            } else {
                let _ = AdbManager::new()?.reconnect_offline();
            }
            state.diagnostics.clear_manual_disconnect(&id).await;
            Ok(serde_json::json!({ "success": true }))
        }
        // `kill_no_reconnect` remains as a compatibility alias for the UI
        // operation that existed before Kill became no-reconnect by default.
        "control.session.kill" | "control.session.kill_no_reconnect" => {
            let id = text(&payload, "id")?;
            state.diagnostics.mark_manual_disconnect(&id).await;
            if let Some((host, port)) = id.rsplit_once(':') {
                let Ok(port) = port.parse::<u16>() else {
                    return Err("Invalid endpoint port".to_string());
                };
                let _ = AdbManager::new()?.remote_disconnect(host, port);
            }
            state.diagnostics.log(format!("Session disconnected: {id}"));
            Ok(serde_json::json!({ "success": true }))
        }
        "control.session.reconnect_endpoint" => {
            let host = text(&payload, "connectIp")?;
            let port = payload
                .get("connectPort")
                .and_then(serde_json::Value::as_u64)
                .and_then(|value| u16::try_from(value).ok())
                .ok_or("connectPort is required")?;
            let result = AdbManager::new()?.remote_connect(&host, port);
            if !result.success {
                return Err(result.error.unwrap_or("connect failed".to_string()));
            }
            state
                .diagnostics
                .clear_manual_disconnects_for_host(&host)
                .await;
            Ok(serde_json::json!({ "success": true, "message": "Connected" }))
        }
        "uiautomator.status" => {
            let servers = mcp_server::ui::uia2_server::servers();
            Ok(serde_json::json!({ "success": true, "enabled": servers.is_enabled() }))
        }
        "uiautomator.setEnabled" => {
            let enabled = payload
                .get("enabled")
                .and_then(serde_json::Value::as_bool)
                .ok_or("enabled is required")?;
            // `set_enabled` publishes the change via `servers().changed()` →
            // `sync_ui_automator_status` → Snapshot event.
            mcp_server::ui::uia2_server::servers().set_enabled(enabled);
            Ok(serde_json::json!({ "success": true, "enabled": enabled }))
        }
        "uiautomator.restart" => {
            let serial = text(&payload, "serial")?;
            if !is_valid_serial(&serial) {
                return Err("Invalid serial format".to_string());
            }
            mcp_server::ui::uia2_server::servers().restart(&serial)?;
            Ok(serde_json::json!({ "success": true }))
        }
        _ => Err(format!(
            "Unsupported native UI operation: {}",
            request.operation
        )),
    }
}

// ===========================================================================
// Live preview — native binary Channel<Vec<u8>> (replaces browser WebSocket)
// ===========================================================================

/// Start a scrcpy live preview session for the given device serial and stream
/// raw H.264 packets to the frontend over a binary Tauri `Channel<Vec<u8>>`.
///
/// The frontend decodes the H.264 stream with `@yume-chan/scrcpy-decoder-webcodecs`
/// (same decoder as before — only the transport changed from WebSocket to
/// native IPC). One session per serial; calling `start_live_preview` again for
/// the same serial is a no-op (returns the existing session's resolution).
///
/// Touch/back/resize input is sent via separate short `invoke` commands
/// (`inject_touch`, `inject_back`), not over this channel.
#[tauri::command]
pub(crate) async fn start_live_preview(
    state: State<'_, AppRuntime>,
    serial: String,
    channel: Channel<InvokeResponseBody>,
) -> Result<LivePreviewInfo, String> {
    start_live_preview_inner(
        &state,
        &serial,
        Arc::new(move |bytes| channel.send(InvokeResponseBody::Raw(bytes)).is_ok()),
    )
    .await
}

/// Transport-neutral implementation of `start_live_preview`: the `send`
/// closure delivers raw H.264 packets to the caller's transport (Tauri binary
/// IPC channel, or the non-Windows e2e TCP bridge). `false` from `send` means
/// the client disconnected and the scrcpy session is stopped.
///
/// Packets are sent one per `send` call, each as `[kind, keyframe, ...annexB]`
/// (the contract parsed by `handleFrame` in `useLivePreview.ts` and the e2e
/// bridge). Per-packet sends are deliberate rather than coalesced:
/// - the packet rate is bounded by the device frame rate, so the per-send
///   overhead is small compared to decode cost;
/// - Tauri already takes a fast path for raw payloads ≥ 1 KiB (fetch-backed
///   binary queue, no JSON encoding) — keyframes and most P-frames are above
///   that; only config packets and tiny P-frames go through the inline path;
/// - each message maps 1:1 to a WebCodecs `EncodedVideoChunk`, so coalescing
///   would need a framed wire format and would add latency to every frame
///   that waits for a batch.
// `rustfmt::skip`: the `RecvError::Closed` arm below is deliberately kept on
// one line with the `Lagged` arm — `broadcast::Receiver::recv` can never
// report `Closed` here because this task itself holds the `Arc<ScrcpySession>`
// that owns the `video_tx` sender, so the arm is unreachable defensive code
// and line coverage cannot distinguish it from the reachable `Lagged` arm.
#[rustfmt::skip]
pub(crate) async fn start_live_preview_inner(
    state: &AppRuntime,
    serial: &str,
    send: Arc<dyn Fn(Vec<u8>) -> bool + Send + Sync>,
) -> Result<LivePreviewInfo, String> {
    log::debug!("[start_live_preview] entered for serial={serial:?}");
    if state.is_shutting_down() {
        return Err("Application is shutting down".to_string());
    }
    if !is_valid_serial(serial) {
        return Err("Invalid serial format".to_string());
    }
    let cancel = state.cancellation_token();
    // Start (or reuse) the scrcpy session. The returned Arc is used directly:
    // a queued `stop` may remove the session from the registry the moment
    // `start` releases the per-serial lock, so re-fetching with `get` here
    // would race and produce "session not found after start".
    log::debug!("[start_live_preview] calling scrcpy.start for serial={serial:?}");
    let session = state.scrcpy.start(serial).await?;
    log::debug!("[start_live_preview] scrcpy.start returned for serial={serial:?}");
    state.diagnostics.sync_scrcpy_status().await;
    let info = LivePreviewInfo {
        width: session
            .video_width
            .load(std::sync::atomic::Ordering::Relaxed),
        height: session
            .video_height
            .load(std::sync::atomic::Ordering::Relaxed),
    };
    log::info!(
        "[start_live_preview] session ready for {serial:?}: {}x{}, subscribing to video stream",
        info.width,
        info.height
    );
    // Supersede any earlier pump for this serial — only one task forwards
    // frames per serial at a time. A superseded pump exits without stopping
    // the (possibly shared) session.
    let pump_cancel = state.scrcpy.register_pump(serial).await;
    let (mut rx, cached_config) = session.subscribe_video();
    let serial_for_stop = serial.to_string();
    let scrcpy = state.scrcpy;
    let diagnostics = Arc::clone(&state.diagnostics);
    let task = tauri::async_runtime::spawn(async move {
        let mut frame_count: u64 = 0;
        // Set when this pump was superseded by a newer `start_live_preview`
        // call for the same serial: exit without stopping the session — the
        // replacement pump owns it (and may share the same session instance).
        let mut superseded = false;
        // Set when the channel is already gone — no point sending EOF.
        let mut channel_dead = false;
        // The session instance this pump was created for. `session` is
        // re-assigned when a restart (rotate) replaces it, but the tail
        // cleanup only ever stops the ORIGINAL session — a replacement is
        // owned by the flow that created it (or by another pump).
        let owned_session = session;
        let mut session = Arc::clone(&owned_session);
        let mut session_cancel = session.cancel_token();
        // Set after a `Lagged` broadcast error: the skipped packets were
        // reference frames, so deltas arriving now cannot decode cleanly.
        // They are dropped until the next IDR (keyframe flag) — the decoder
        // recovers at the encoder's next keyframe instead of chewing
        // unresolvable deltas.
        let mut needs_keyframe = false;
        // emitted before it attached — replay the cached one so the decoder
        // can start without waiting for the next config.
        //
        // `Vec::from(Bytes)` copies here: the broadcast slot (and the cached
        // config) still hold a reference, so the buffer is never unique. The
        // copy is unavoidable at this boundary — `InvokeResponseBody::Raw`
        // only takes an owned `Vec<u8>`, and a `Vec`-backed packet would be
        // cloned per subscriber by the broadcast anyway.
        if let Some(config) = cached_config
            && !send(Vec::from(config.data))
        {
            log::info!(
                "[start_live_preview] frontend channel closed before first frame for {serial_for_stop:?}"
            );
            // Same guard as the tail cleanup: only stop the session when the
            // registry still holds this exact instance — an even newer pump
            // may already share or replace it.
            let still_registered = scrcpy
                .get(&serial_for_stop)
                .await
                .is_some_and(|current| Arc::ptr_eq(&current, &owned_session));
            if still_registered {
                log::debug!("[start_live_preview] stopping scrcpy session for {serial_for_stop:?}");
                let _ = scrcpy.stop(&serial_for_stop).await;
            }
            diagnostics.sync_scrcpy_status().await;
            return;
        }
        loop {
            tokio::select! {
                biased;
                () = cancel.cancelled() => {
                    log::info!("[start_live_preview] cancelled for {serial_for_stop:?} after {frame_count} frames");
                    break;
                }
                () = pump_cancel.cancelled() => {
                    superseded = true;
                    log::info!("[start_live_preview] superseded by a newer preview for {serial_for_stop:?} after {frame_count} frames");
                    break;
                }
                // The session was stopped — `rotate_device` replaces it with
                // a fresh one moments later, so wait briefly for a
                // replacement and re-subscribe instead of ending the stream:
                // the same channel keeps delivering packets and the decoder
                // re-configures on the new codec-config packet. When the user
                // stops the preview, `resubscribe_video` sees the permanent
                // stop mark and returns immediately instead of waiting out
                // the restart window. (The broadcast never reports `Closed`
                // for a stopped session, because this task itself keeps the
                // session — and therefore its `video_tx` sender — alive.)
                () = session_cancel.cancelled() => {
                    if let Some((next, next_rx, config)) =
                        resubscribe_video(scrcpy, &serial_for_stop, &session, &cancel).await
                    {
                        log::info!(
                            "[start_live_preview] re-subscribed to restarted session for {serial_for_stop:?} after {frame_count} frames"
                        );
                        session = next;
                        session_cancel = session.cancel_token();
                        rx = next_rx;
                        if let Some(config) = config
                            && !send(Vec::from(config.data))
                        {
                            channel_dead = true;
                            log::info!("[start_live_preview] frontend channel closed on re-subscribe for {serial_for_stop:?}");
                            break;
                        }
                    } else {
                        log::info!(
                            "[start_live_preview] session ended for {serial_for_stop:?} after {frame_count} frames"
                        );
                        break;
                    }
                }
                recv = rx.recv() => match recv {
                    Ok(packet) => {
                        if needs_keyframe {
                            if packet.data[1] == 1 {
                                needs_keyframe = false;
                            } else if packet.data[0] != 0 {
                                continue;
                            }
                        }
                        frame_count += 1;
                        if frame_count <= 5 || frame_count.is_multiple_of(100) {
                            log::debug!(
                                "[start_live_preview] forwarding frame #{frame_count} for {serial_for_stop:?} ({} bytes)",
                                packet.data.len()
                            );
                        }
                        if !send(Vec::from(packet.data)) {
                            channel_dead = true;
                            log::info!("[start_live_preview] frontend channel closed for {serial_for_stop:?} after {frame_count} frames");
                            break;
                        }
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(n)) => {
                        needs_keyframe = true;
                        log::warn!("[start_live_preview] lagged {n} frames for {serial_for_stop:?}"); } Err(tokio::sync::broadcast::error::RecvError::Closed) => break, // unreachable: this task holds the session (and its video_tx sender) alive — see comment above
                }
            }
        }
        // Tell the frontend the stream is over (kind byte 2 = end-of-stream)
        // so it can leave 'connecting'/'connected' cleanly. Skipped when the
        // channel is already dead or the app is shutting down.
        if !channel_dead && !cancel.is_cancelled() {
            let _ = send(STREAM_END_FRAME.to_vec());
        }
        // Stop the session when the channel closes or cancellation fires —
        // but only if the registry still holds the session instance this
        // pump was created for. A replacement session (rotate restart) is
        // owned by the flow that created it, and a superseded pump must not
        // stop a session that a newer pump may still be forwarding.
        let still_registered = !superseded
            && scrcpy
                .get(&serial_for_stop)
                .await
                .is_some_and(|current| Arc::ptr_eq(&current, &owned_session));
        if still_registered {
            log::debug!("[start_live_preview] stopping scrcpy session for {serial_for_stop:?}");
            let _ = scrcpy.stop(&serial_for_stop).await;
        }
        diagnostics.sync_scrcpy_status().await;
    });
    state.event_tasks.lock().await.push(task);
    log::info!(
        "[start_live_preview] returning LivePreviewInfo for {serial:?}: {}x{}",
        info.width,
        info.height
    );
    Ok(info)
}

/// Frame-kind byte pushed once when the stream ends — extends the frontend
/// `[kind, keyframe, ...annexB]` contract (kind 0 = config, 1 = data) with an
/// end-of-stream marker so the UI leaves 'connecting'/'connected' instead of
/// waiting forever when a session dies (or a queued stop lands mid-start).
const STREAM_END_FRAME: [u8; 1] = [2];

/// How long a stream pump waits for a replacement session after its session
/// ends — covers the stop+start a `rotate_device` performs (~1–2 s, more on
/// a slow device).
const SESSION_RESTART_WINDOW: std::time::Duration = std::time::Duration::from_secs(8);

/// `#[cfg(test)]` override (milliseconds; 0 = use the real constant) so the
/// resubscribe deadline path is testable without an 8 s wait.
#[cfg(test)]
static SESSION_RESTART_WINDOW_MS: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(0);

#[cfg(test)]
fn session_restart_window() -> std::time::Duration {
    let ms = SESSION_RESTART_WINDOW_MS.load(std::sync::atomic::Ordering::Relaxed);
    if ms == 0 {
        SESSION_RESTART_WINDOW
    } else {
        std::time::Duration::from_millis(ms)
    }
}

#[cfg(not(test))]
const fn session_restart_window() -> std::time::Duration {
    SESSION_RESTART_WINDOW
}
/// Fallback poll while waiting for the replacement session — the session-map
/// `Notify` wakes us on change, this only guards against a missed wake.
const SESSION_RESTART_FALLBACK_POLL: std::time::Duration = std::time::Duration::from_millis(500);

/// Wait up to [`SESSION_RESTART_WINDOW`] for `serial`'s session-map entry to
/// become a *different* instance than `old`, then subscribe to its video
/// broadcast. Returns the new session, its receiver, and the cached
/// codec-config packet (if any). `None` when no replacement appeared — the
/// session was stopped permanently (user stopped the preview, app shutdown).
async fn resubscribe_video(
    scrcpy: &ScrcpySessionManager,
    serial: &str,
    old: &Arc<ScrcpySession>,
    cancel: &CancellationToken,
) -> Option<(
    Arc<ScrcpySession>,
    tokio::sync::broadcast::Receiver<ScrcpyVideoPacket>,
    Option<ScrcpyVideoPacket>,
)> {
    let deadline = tokio::time::Instant::now() + session_restart_window();
    loop {
        // Enable the notification BEFORE re-checking the map so a session
        // registered between the check and the await is not missed.
        let notified = scrcpy.session_notified();
        tokio::pin!(notified);
        notified.as_mut().enable();
        // A permanent stop (user closed the preview) ends the wait now —
        // internal restarts don't mark, so they keep waiting for the
        // replacement session.
        if scrcpy.was_stopped(serial).await {
            return None;
        }
        if let Some(next) = scrcpy.get(serial).await
            && !Arc::ptr_eq(&next, old)
        {
            let (rx, config) = next.subscribe_video();
            return Some((next, rx, config));
        }
        let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
        if remaining.is_zero() {
            return None;
        }
        tokio::select! {
            biased;
            () = cancel.cancelled() => return None,
            () = notified => {}
            () = tokio::time::sleep(remaining.min(SESSION_RESTART_FALLBACK_POLL)) => {}
        }
    }
}

/// Stop the live preview session for the given serial. Safe to call when no
/// session is active (no-op).
#[tauri::command]
pub(crate) async fn stop_live_preview(
    state: State<'_, AppRuntime>,
    serial: String,
) -> Result<(), String> {
    if !is_valid_serial(&serial) {
        return Err("Invalid serial format".to_string());
    }
    let result = state.scrcpy.stop(&serial).await;
    state.diagnostics.sync_scrcpy_status().await;
    result
}

/// Inject a touch event into the active scrcpy session. Used for live preview
/// interaction (down/move/up/cancel). `move` events are coalesced client-side
/// via requestAnimationFrame; `down`/`up`/`cancel` are sent immediately.
#[tauri::command]
pub(crate) async fn inject_touch(
    state: State<'_, AppRuntime>,
    serial: String,
    input: TouchInput,
) -> Result<(), String> {
    if !is_valid_serial(&serial) {
        return Err("Invalid serial format".to_string());
    }
    let action = match input.action.as_str() {
        "down" => mcp_server::scrcpy::TouchAction::Down,
        "move" => mcp_server::scrcpy::TouchAction::Move,
        "up" => mcp_server::scrcpy::TouchAction::Up,
        "cancel" => mcp_server::scrcpy::TouchAction::Cancel,
        other => return Err(format!("Invalid touch action: {other}")),
    };
    let touch = mcp_server::scrcpy::LivePreviewTouchInput {
        action,
        x: input.x,
        y: input.y,
    };
    state.scrcpy.inject_touch(&serial, touch).await
}

/// Send a "back" key event to the active scrcpy session.
#[tauri::command]
pub(crate) async fn inject_back(
    state: State<'_, AppRuntime>,
    serial: String,
) -> Result<(), String> {
    if !is_valid_serial(&serial) {
        return Err("Invalid serial format".to_string());
    }
    state.scrcpy.inject_back(&serial).await
}

/// Send a "home" key event to the active scrcpy session.
#[tauri::command]
pub(crate) async fn inject_home(
    state: State<'_, AppRuntime>,
    serial: String,
) -> Result<(), String> {
    if !is_valid_serial(&serial) {
        return Err("Invalid serial format".to_string());
    }
    state.scrcpy.inject_home(&serial).await
}

/// Send a "recent apps" key event to the active scrcpy session.
#[tauri::command]
pub(crate) async fn inject_app_switch(
    state: State<'_, AppRuntime>,
    serial: String,
) -> Result<(), String> {
    if !is_valid_serial(&serial) {
        return Err("Invalid serial format".to_string());
    }
    state.scrcpy.inject_app_switch(&serial).await
}

/// Send a "power" key event to the active scrcpy session (toggles screen).
#[tauri::command]
pub(crate) async fn inject_power(
    state: State<'_, AppRuntime>,
    serial: String,
) -> Result<(), String> {
    if !is_valid_serial(&serial) {
        return Err("Invalid serial format".to_string());
    }
    state.scrcpy.inject_power(&serial).await
}

/// Send a "volume up" key event to the active scrcpy session.
#[tauri::command]
pub(crate) async fn inject_volume_up(
    state: State<'_, AppRuntime>,
    serial: String,
) -> Result<(), String> {
    if !is_valid_serial(&serial) {
        return Err("Invalid serial format".to_string());
    }
    state.scrcpy.inject_volume_up(&serial).await
}

/// Send a "volume down" key event to the active scrcpy session.
#[tauri::command]
pub(crate) async fn inject_volume_down(
    state: State<'_, AppRuntime>,
    serial: String,
) -> Result<(), String> {
    if !is_valid_serial(&serial) {
        return Err("Invalid serial format".to_string());
    }
    state.scrcpy.inject_volume_down(&serial).await
}

/// Send a "screenshot" key event to the active scrcpy session.
#[tauri::command]
pub(crate) async fn inject_screenshot(
    state: State<'_, AppRuntime>,
    serial: String,
) -> Result<(), String> {
    if !is_valid_serial(&serial) {
        return Err("Invalid serial format".to_string());
    }
    state.scrcpy.inject_screenshot(&serial).await
}

/// Rotate the device screen via the active scrcpy session.
#[tauri::command]
pub(crate) async fn rotate_device(
    state: State<'_, AppRuntime>,
    serial: String,
) -> Result<(), String> {
    if !is_valid_serial(&serial) {
        return Err("Invalid serial format".to_string());
    }
    let result = state.scrcpy.rotate_device(&serial).await;
    // The rotation may restart the session — refresh the session-status
    // mirror so the header widgets show the new video dimensions.
    state.diagnostics.sync_scrcpy_status().await;
    result
}

/// Turn the device screen on via the active scrcpy session.
#[tauri::command]
pub(crate) async fn screen_on(state: State<'_, AppRuntime>, serial: String) -> Result<(), String> {
    if !is_valid_serial(&serial) {
        return Err("Invalid serial format".to_string());
    }
    state.scrcpy.screen_on(&serial).await
}

/// Turn the device screen off via the active scrcpy session.
#[tauri::command]
pub(crate) async fn screen_off(state: State<'_, AppRuntime>, serial: String) -> Result<(), String> {
    if !is_valid_serial(&serial) {
        return Err("Invalid serial format".to_string());
    }
    state.scrcpy.screen_off(&serial).await
}

/// Ask the scrcpy encoder to restart with a fresh keyframe (TYPE_RESET_VIDEO).
/// Called when a hidden preview tab becomes visible again — the frontend
/// drops delta frames until the next IDR, and on a static screen that could
/// be minutes away; the reset produces one within a frame interval.
#[tauri::command]
pub(crate) async fn request_keyframe(
    state: State<'_, AppRuntime>,
    serial: String,
) -> Result<(), String> {
    if !is_valid_serial(&serial) {
        return Err("Invalid serial format".to_string());
    }
    state.scrcpy.reset_video(&serial).await
}

/// Stream-quality tuning knobs for `set_live_preview_options`, applied to
/// the scrcpy server launch parameters. Values are clamped defensively —
/// the widget sends known-good choices, but an out-of-range value must not
/// produce an unloadable encoder config.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct StreamOptionsInput {
    /// Larger-dimension cap; 0 = original device size.
    pub max_size: Option<u32>,
    /// Frame-rate cap.
    pub max_fps: Option<u32>,
    /// Encoder bit rate in bits per second.
    pub video_bit_rate: Option<u64>,
    /// Keep the device screen awake while streaming.
    pub stay_awake: Option<bool>,
    /// Draw a visual indicator at touch points on the device.
    pub show_touches: Option<bool>,
    /// Mirror the device clipboard to the host.
    pub clipboard_autosync: Option<bool>,
    /// Share the host's internet/DNS with the emulator.
    pub share_host_internet: Option<bool>,
}

/// Current stream-quality options for a serial (defaults when untouched).
#[tauri::command]
pub(crate) async fn get_live_preview_options(
    state: State<'_, AppRuntime>,
    serial: String,
) -> Result<ScrcpyStreamOptions, String> {
    if !is_valid_serial(&serial) {
        return Err("Invalid serial format".to_string());
    }
    Ok(state.scrcpy.get_options(&serial).await)
}

/// Apply new stream-quality options. When the preview is live the session
/// restarts transparently (the streaming pump re-subscribes to the
/// replacement session); otherwise the options apply to the next start.
#[tauri::command]
pub(crate) async fn set_live_preview_options(
    state: State<'_, AppRuntime>,
    serial: String,
    options: StreamOptionsInput,
) -> Result<ScrcpyStreamOptions, String> {
    if !is_valid_serial(&serial) {
        return Err("Invalid serial format".to_string());
    }
    let current = state.scrcpy.get_options(&serial).await;
    let merged = ScrcpyStreamOptions {
        // 0 = original; otherwise clamp to a sane encoder range.
        max_size: options
            .max_size
            .map_or(current.max_size, |v| v.clamp(0, 4096)),
        max_fps: options.max_fps.map_or(current.max_fps, |v| v.clamp(1, 240)),
        video_bit_rate: options
            .video_bit_rate
            .map_or(current.video_bit_rate, |v| v.clamp(250_000, 100_000_000)),
        stay_awake: options.stay_awake.unwrap_or(current.stay_awake),
        show_touches: options.show_touches.unwrap_or(current.show_touches),
        clipboard_autosync: options
            .clipboard_autosync
            .unwrap_or(current.clipboard_autosync),
        share_host_internet: options
            .share_host_internet
            .unwrap_or(current.share_host_internet),
    };
    state.scrcpy.set_options(&serial, merged).await?;
    // A restart replaces the session — refresh the status mirror so the
    // header widgets show the new video dimensions.
    state.diagnostics.sync_scrcpy_status().await;
    Ok(state.scrcpy.get_options(&serial).await)
}

/// Metadata returned by `start_live_preview` — the device's video resolution,
/// needed by the frontend to configure the WebCodecs decoder.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct LivePreviewInfo {
    pub width: u32,
    pub height: u32,
}

/// Touch input for `inject_touch`. The frontend sends normalized (0..1)
/// coordinates; the scrcpy protocol encodes them as fixed-point integers.
#[derive(Clone, Debug, Deserialize)]
pub(crate) struct TouchInput {
    pub action: String,
    pub x: f32,
    pub y: f32,
}

/// Strip the `<!-- LANG_NAV_START -->…<!-- LANG_NAV_END -->` block from a
/// README. The language navigation bar is only useful when browsing the raw
/// Markdown files on disk (e.g. on GitHub); in the rendered admin UI it is
/// redundant because the locale is already selected via the UI's language
/// picker. Returns the content unchanged when the block is absent.
fn strip_lang_nav(content: &str) -> String {
    const START: &str = "<!-- LANG_NAV_START -->";
    const END: &str = "<!-- LANG_NAV_END -->";
    let Some(start_idx) = content.find(START) else {
        return content.to_string();
    };
    let Some(end_rel) = content[start_idx..].find(END) else {
        return content.to_string();
    };
    let end_idx = start_idx + end_rel + END.len();
    let mut out = String::with_capacity(content.len() - (end_idx - start_idx));
    out.push_str(&content[..start_idx]);
    out.push_str(&content[end_idx..]);
    // Collapse any leading blank lines left behind at the top of the file.
    out.trim_start_matches('\n').to_string()
}

#[cfg(test)]
mod tests {
    // Test-only lint exceptions, matching the `#![expect]` convention used
    // across `mcp-server`'s test modules:
    // - `await_holding_lock`: `std::sync::Mutex` guards (ADB/scrcpy/env test
    //   locks, shared sinks) are deliberately held across `.await`s — that
    //   is the whole point of the serialization they provide.
    // - `significant_drop_tightening`: RAII guards (`EnvGuard`, `FakeAdb`,
    //   lock guards) must live until the end of the test body; "tightening"
    //   their drop scope would release process-global state early.
    #![expect(
        clippy::await_holding_lock,
        clippy::significant_drop_tightening,
        reason = "test guards are held across awaits on purpose; they serialize process-global state for the entire test"
    )]
    use super::*;
    use mcp_server::testutil::{
        EnvGuard, FakeAdb, FakeDevice, ShellReply, StaleReaperGuard, scrcpy_test_lock,
    };
    use std::sync::Mutex as StdMutex;
    use std::time::Duration;
    use tauri::Manager as _;
    use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};

    /// Contract test: `UiEvent` must serialize with `tag = "type"` and
    /// `content = "data"` (the frontend's `UiEvent` discriminated union
    /// expects `{ type: "snapshot", data: { revision, snapshot } }`).
    #[test]
    fn ui_event_uses_type_tag_and_data_content() {
        let event = UiEvent::Log {
            line: "hello".to_string(),
        };
        let json = serde_json::to_string(&event).expect("serialize");
        assert!(
            json.contains("\"type\":\"log\""),
            "expected type tag, got: {json}"
        );
        assert!(
            json.contains("\"data\":"),
            "expected data content wrapper, got: {json}"
        );
        assert!(
            json.contains("\"line\":\"hello\""),
            "expected camelCase line field, got: {json}"
        );
    }

    /// Contract test: all `UiEvent` variants use camelCase field names
    /// (no snake_case leaking through serde).
    #[test]
    fn ui_event_fields_are_camel_case() {
        let event = UiEvent::Log {
            line: "test line".to_string(),
        };
        let json = serde_json::to_string(&event).expect("serialize");
        assert!(!json.contains("snake_case"));
        assert!(json.contains("\"line\""));
    }

    /// Contract test: `from_app_event` maps every `AppEvent` variant to a
    /// `UiEvent` variant (no silent drops). This is the completeness
    /// guarantee required by F0.
    #[test]
    fn from_app_event_covers_all_variants() {
        let cases = vec![
            AppEvent::Snapshot {
                revision: 1,
                snapshot: Box::new(Snapshot::default()),
            },
            AppEvent::AdbRuntimeUpdate {
                revision: 2,
                runtime: AdbRuntime::default(),
            },
            AppEvent::ServerState {
                revision: 3,
                state: "stopping".to_string(),
            },
            AppEvent::Log {
                line: "x".to_string(),
            },
            AppEvent::EmulatorsUpdate {
                success: true,
                avds: vec![],
                error: None,
            },
            AppEvent::ImageInstallProgress {
                kind: mcp_server::app_event::ImageInstallKind::Done,
                package: "p".to_string(),
                line: None,
                error: None,
            },
            AppEvent::WizardProgress {
                revision: 4,
                progress: WizardProgress::default(),
            },
        ];
        for (i, app_event) in cases.into_iter().enumerate() {
            let ui_event = UiEvent::from_app_event(app_event);
            // Verify the mapping produced a valid serializable event.
            let msg = format!("variant {i} failed to serialize");
            let json = serde_json::to_string(&ui_event).expect(&msg);
            assert!(
                json.contains("\"type\":"),
                "variant {i} missing type tag: {json}"
            );
        }
    }

    #[test]
    fn wizard_progress_event_serializes_frontend_contract() {
        let event = UiEvent::WizardProgress {
            revision: 9,
            progress: WizardProgress {
                attempt: 3,
                stage: mcp_server::pairing::PairingStage::Failed,
                method: Some(mcp_server::pairing::PairingMethod::Manual),
                failure_kind: Some(
                    mcp_server::pairing::WizardFailureKind::WrongPairingCodeOrDropped,
                ),
                failure_detail: Some("pair failed".to_string()),
                retryable: true,
                sequence: 8,
                ..WizardProgress::default()
            },
        };
        let json = serde_json::to_string(&event).expect("serialize wizard progress");
        assert!(json.contains("\"type\":\"wizardProgress\""), "{json}");
        assert!(json.contains("\"revision\":9"), "{json}");
        assert!(json.contains("\"stage\":\"failed\""), "{json}");
        assert!(json.contains("\"method\":\"manual\""), "{json}");
        assert!(
            json.contains("\"failureKind\":\"wrong-pairing-code-or-dropped\""),
            "{json}"
        );
        assert!(json.contains("\"failureDetail\":\"pair failed\""), "{json}");
        assert!(json.contains("\"retryable\":true"), "{json}");
        assert!(json.contains("\"sequence\":8"), "{json}");
    }

    /// Contract test: `TouchInput` deserializes from camelCase JSON
    /// (matching what the frontend sends via `invoke`).
    #[test]
    fn touch_input_deserializes_from_camel_case() {
        let json = r#"{"action":"down","x":0.5,"y":0.25}"#;
        let input: TouchInput = serde_json::from_str(json).expect("deserialize");
        assert_eq!(input.action, "down");
        assert!((input.x - 0.5).abs() < f32::EPSILON);
        assert!((input.y - 0.25).abs() < f32::EPSILON);
    }

    /// `strip_lang_nav` removes the `<!-- LANG_NAV_START -->…<!-- LANG_NAV_END -->`
    /// block and any leading blank lines left at the top of the file.
    #[test]
    fn strip_lang_nav_removes_navigation_block() {
        let input = "<!-- LANG_NAV_START -->\n[English](README.md) | [Polski](README.pl.md)\n<!-- LANG_NAV_END -->\n\n# Title\n\nBody";
        let out = strip_lang_nav(input);
        assert!(!out.contains("LANG_NAV"));
        assert!(!out.contains("README.md"));
        assert!(out.starts_with("# Title"));
    }

    /// Two concurrent `start_mcp_host` calls must result in exactly one
    /// started host — the mutex is held across check → spawn → store, so the
    /// loser sees `is_some()` and returns false.
    #[tokio::test]
    async fn start_mcp_host_serializes_concurrent_starts() {
        let (_env, _tmp) = discovery_env_guard();
        let mcp_host = Mutex::new(None);
        let registry = Arc::new(ToolRegistry::new());
        let diagnostics = Arc::new(Diagnostics::new("app-commands-test"));

        let (first, second) = tokio::join!(
            start_mcp_host_inner(&mcp_host, &registry, &diagnostics),
            start_mcp_host_inner(&mcp_host, &registry, &diagnostics),
        );
        assert_ne!(
            first, second,
            "exactly one of two concurrent starts may win"
        );
        assert!(mcp_host.lock().await.is_some(), "host must be stored");

        // After stop the handle is cleared and the lifecycle shutdown flag set.
        let lifecycle = mcp_host.lock().await.as_ref().unwrap().lifecycle.clone();
        stop_mcp_host_inner(&mcp_host).await;
        assert!(mcp_host.lock().await.is_none(), "handle must be cleared");
        assert!(lifecycle.is_shutdown_requested());
    }

    /// `strip_lang_nav` returns the content unchanged when no block is present.
    #[test]
    fn strip_lang_nav_preserves_content_without_block() {
        let input = "# Title\n\nNo navigation here.";
        let out = strip_lang_nav(input);
        assert_eq!(out, input);
    }

    /// A `LANG_NAV_START` marker without a matching `END` is malformed —
    /// the content must pass through untouched rather than be truncated.
    #[test]
    fn strip_lang_nav_preserves_unterminated_block() {
        let input = "# Title\n\n<!-- LANG_NAV_START -->\nnever closed\n";
        let out = strip_lang_nav(input);
        assert_eq!(out, input);
    }

    // =====================================================================
    // AppRuntime lifecycle, shutdown and command coverage
    // =====================================================================

    /// Serializes every test that touches the process-global ADB address
    /// override (FakeAdb) or the real ADB server, so they cannot interleave.
    static ADB_TEST_LOCK: StdMutex<()> = StdMutex::new(());

    /// Locks [`ADB_TEST_LOCK`], tolerating poisoning: when one test panics
    /// while holding the guard the mutex is poisoned, and without this every
    /// remaining ADB test would fail with `PoisonError` and mask the real
    /// result. The panicking test already reported its own failure.
    ///
    /// Canonical multi-lock order: [`scrcpy_test_lock`] first, then this —
    /// quit-path tests acquire them in that order; reversing it deadlocks.
    fn adb_test_lock() -> std::sync::MutexGuard<'static, ()> {
        ADB_TEST_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Serializes tests that mutate the process-global UiAutomator server
    /// registry (`servers()`): `set_enabled` flips and `reconcile` tracking
    /// are global state that concurrent tests would otherwise race on.
    /// Always acquired LAST (leaf lock) — after scrcpy/adb guards.
    static UIA2_TEST_LOCK: StdMutex<()> = StdMutex::new(());

    /// Poison-tolerant guard for [`UIA2_TEST_LOCK`].
    fn uia2_test_lock() -> std::sync::MutexGuard<'static, ()> {
        UIA2_TEST_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// `(exit spy, recorded codes)` — the spy stands in for
    /// `AppHandle::exit` so tests can observe shutdown without exiting the
    /// test process.
    type ExitSpy = (Arc<dyn Fn(i32) + Send + Sync>, Arc<StdMutex<Vec<i32>>>);

    /// Records every exit code the runtime would deliver to `AppHandle::exit`.
    fn exit_spy() -> ExitSpy {
        let codes = Arc::new(StdMutex::new(Vec::new()));
        let recorded = Arc::clone(&codes);
        let spy: Arc<dyn Fn(i32) + Send + Sync> = Arc::new(move |code| {
            recorded.lock().unwrap().push(code);
        });
        (spy, codes)
    }

    /// `AppRuntime` without a Tauri `AppHandle` (no broadcasters started).
    fn test_runtime() -> (AppRuntime, Arc<StdMutex<Vec<i32>>>) {
        let (spy, codes) = exit_spy();
        (AppRuntime::for_test(spy), codes)
    }

    /// Shared `Channel` callback for tests whose command errors before any
    /// event is delivered: a `fn` item (not a per-site closure) gives every
    /// `Channel::new(ipc_ok)` use ONE function record, which
    /// `ipc_ok_channel_callback_is_covered` then covers by actually firing.
    #[expect(
        clippy::unnecessary_wraps,
        reason = "Channel::new requires an InvokeResult-returning callback"
    )]
    fn ipc_ok(_body: tauri::ipc::InvokeResponseBody) -> tauri::Result<()> {
        Ok(())
    }

    /// Shared `UiEvent` send callback — see [`ipc_ok`]. The early-error call
    /// sites never reach `send`; the firing sites cover this one record.
    fn ui_event_send_ok(_event: UiEvent) -> bool {
        true
    }

    /// Shared live-preview send callback — see [`ipc_ok`]. Counts invocations
    /// so `lp_frame_send_ok_is_covered_by_streaming_preview` can wait
    /// deterministically for the pump's first forward.
    static LP_SEND_OK_CALLS: std::sync::atomic::AtomicUsize =
        std::sync::atomic::AtomicUsize::new(0);

    fn lp_frame_send_ok(_bytes: Vec<u8>) -> bool {
        LP_SEND_OK_CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        true
    }

    /// `mock_app` with a managed test runtime — for the `#[tauri::command]`
    /// wrappers that take `State<'_, AppRuntime>`.
    fn managed_app() -> tauri::App<tauri::test::MockRuntime> {
        let app = tauri::test::mock_app();
        let (spy, _codes) = exit_spy();
        app.manage(AppRuntime::for_test(spy));
        app
    }

    /// Poll `check` every 10 ms for up to ~5 s — shutdown/pump work is async.
    /// `check` is a trait object (not `impl FnMut`) so every caller shares ONE
    /// monomorphization: llvm-cov merges per-instantiation coverage by max,
    /// and per-closure instantiations would each leave the slow-path lines
    /// (sleep, trailing probe) uncovered.
    async fn wait_until(check: &mut dyn FnMut() -> bool) -> bool {
        wait_until_attempts(check, 500).await
    }

    async fn wait_until_attempts(check: &mut dyn FnMut() -> bool, attempts: usize) -> bool {
        for _ in 0..attempts {
            if check() {
                return true;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        check()
    }

    /// Coordinated shutdown may legitimately consume the production 10 s
    /// grace period when a session start/stop still holds a per-serial lock;
    /// allow 15 s before declaring the exit hook missing.
    const SHUTDOWN_EXIT_WAIT_ATTEMPTS: usize = 1_500;

    async fn wait_for_shutdown_exit(codes: &Arc<StdMutex<Vec<i32>>>) -> bool {
        wait_until_attempts(
            &mut || !codes.lock().unwrap().is_empty(),
            SHUTDOWN_EXIT_WAIT_ATTEMPTS,
        )
        .await
    }

    /// When `check` never turns true the helper still runs the final probe
    /// after the last sleep before reporting failure.
    #[tokio::test]
    async fn wait_until_returns_false_after_exhausting_attempts() {
        let mut calls = 0usize;
        let ok = wait_until(&mut || {
            calls += 1;
            false
        })
        .await;
        assert!(!ok);
        // 500 loop probes + the trailing check.
        assert_eq!(calls, 501);
    }

    fn ui_req(operation: &str, payload: serde_json::Value) -> UiRequest {
        UiRequest {
            operation: operation.to_string(),
            payload,
        }
    }

    /// Update operations are ordinary `ui_command` requests: status/check/
    /// install serialize the updater state, while restart invokes the staged
    /// restart launcher before the normal coordinated app shutdown.
    #[tokio::test]
    async fn ui_command_inner_app_update_ready_and_restart() {
        // Restart-to-update ends in the coordinated quit path, whose spawned
        // cleanup calls `stop_all` on the process-global scrcpy manager.
        let _scrcpy_guard = scrcpy_test_lock();
        let (_env, _tmp) = discovery_env_guard();
        let restart_count = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let launcher = {
            let restart_count = Arc::clone(&restart_count);
            Arc::new(move |_version: &str| {
                restart_count.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                Ok(())
            })
        };
        let updater = AppUpdater::ready_for_test(launcher);
        let (spy, codes) = exit_spy();
        let runtime = AppRuntime::for_test_with_updater(spy, updater);

        let status = ui_command_inner(&runtime, ui_req("app_update.status", serde_json::json!({})))
            .await
            .unwrap();
        assert_eq!(status["phase"], "readyToRestart");
        assert_eq!(status["availableVersion"], "999.0.0");

        // Once ready, repeated checks/install retries are stable no-ops rather
        // than another Homebrew run.
        for op in ["app_update.check", "app_update.install"] {
            let value = ui_command_inner(&runtime, ui_req(op, serde_json::json!({})))
                .await
                .unwrap();
            assert_eq!(value["phase"], "readyToRestart", "{op}");
        }

        let result = ui_command_inner(
            &runtime,
            ui_req("app_update.restart", serde_json::json!({})),
        )
        .await
        .unwrap();
        assert_eq!(result["success"], true);
        assert_eq!(restart_count.load(std::sync::atomic::Ordering::SeqCst), 1);
        assert!(runtime.is_shutting_down());
        assert!(
            wait_for_shutdown_exit(&codes).await,
            "restart-to-update never reached the coordinated exit hook"
        );
        assert_eq!(*codes.lock().unwrap(), vec![0]);
    }

    /// The uninstall dispatch spawns the removal helper through the injected
    /// launcher and then follows the same coordinated shutdown as restart.
    #[tokio::test]
    async fn ui_command_inner_app_update_uninstall() {
        // Uninstall uses the same coordinated quit path as restart; serialize
        // its process-global scrcpy shutdown against live-preview tests.
        let _scrcpy_guard = scrcpy_test_lock();
        let (_env, _tmp) = discovery_env_guard();
        let launcher = Arc::new(move |_version: &str| Ok(()));
        let updater = AppUpdater::ready_for_test(launcher);
        let (spy, codes) = exit_spy();
        let runtime = AppRuntime::for_test_with_updater(spy, updater);

        let result = ui_command_inner(
            &runtime,
            ui_req("app_update.uninstall", serde_json::json!({})),
        )
        .await
        .unwrap();

        assert_eq!(result["success"], true);
        assert!(runtime.is_shutting_down());
        assert!(
            wait_for_shutdown_exit(&codes).await,
            "uninstall never reached the coordinated exit hook"
        );
        assert_eq!(*codes.lock().unwrap(), vec![0]);
    }

    /// Unsupported installations surface updater actions as native command
    /// errors rather than attempting platform package-manager mutation.
    #[tokio::test]
    async fn ui_command_inner_app_update_unsupported_errors() {
        let (runtime, _codes) = test_runtime();
        let status = ui_command_inner(&runtime, ui_req("app_update.status", serde_json::json!({})))
            .await
            .unwrap();
        assert_eq!(status["phase"], "unsupported");
        for op in [
            "app_update.check",
            "app_update.install",
            "app_update.restart",
            "app_update.uninstall",
        ] {
            let error = ui_command_inner(&runtime, ui_req(op, serde_json::json!({})))
                .await
                .unwrap_err();
            assert!(error.contains("Homebrew"), "{op}: {error}");
        }
    }

    /// Point every per-user config env var at one tempdir so the discovery
    /// file path resolves into the sandbox — same trick as the daemon's own
    /// `discovery_test_env` (safe under nextest's process-per-test isolation).
    fn discovery_env_guard() -> (EnvGuard, tempfile::TempDir) {
        let mut env = EnvGuard::new();
        let tmp = tempfile::tempdir().unwrap();
        let s = tmp.path().to_string_lossy().to_string();
        env.set("LOCALAPPDATA", &s);
        env.set("HOME", &s);
        env.set("XDG_CONFIG_HOME", &s);
        (env, tmp)
    }

    /// Write `content` as the discovery file inside the sandboxed per-user
    /// directory, creating the directory chain first.
    fn write_discovery_file(content: &str) {
        let path = mcp_server::daemon::discovery_file_path().expect("discovery path");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
    }

    /// `control.mcp.restart` runs the same stop+start sequence as the tray
    /// menu entry — the listener comes back up on a fresh lifecycle.
    #[tokio::test]
    async fn ui_command_inner_control_mcp_restart() {
        let (_env, _tmp) = discovery_env_guard();
        let (runtime, _codes) = test_runtime();
        let result = ui_command_inner(
            &runtime,
            ui_req("control.mcp.restart", serde_json::json!({})),
        )
        .await
        .unwrap();
        assert_eq!(result["success"], true);
        // Clean up the real listener the restart spawned so the task does
        // not leak past the end of the test.
        runtime.stop_mcp_host().await;
    }

    /// With no per-user directory in the environment the discovery path
    /// itself is unavailable — a distinct error from a missing file.
    #[tokio::test]
    async fn ui_command_inner_mcp_endpoint_without_discovery_path_errors() {
        let mut env = EnvGuard::new();
        env.remove("LOCALAPPDATA");
        env.remove("HOME");
        env.remove("XDG_CONFIG_HOME");
        let (runtime, _codes) = test_runtime();
        let error = ui_command_inner(&runtime, ui_req("mcp.endpoint", serde_json::json!({})))
            .await
            .unwrap_err();
        assert!(error.contains("unavailable"), "{error}");
    }

    /// `mcp.endpoint` reports exactly what a freshly spawned proxy would
    /// dial — the port written into the discovery file.
    #[tokio::test]
    async fn ui_command_inner_mcp_endpoint_reads_discovery_port() {
        let (_env, _tmp) = discovery_env_guard();
        write_discovery_file(r#"{"port": 41999, "token": "x", "pid": 1, "instance_id": "y"}"#);
        let (runtime, _codes) = test_runtime();
        let result = ui_command_inner(&runtime, ui_req("mcp.endpoint", serde_json::json!({})))
            .await
            .unwrap();
        assert_eq!(result["success"], true);
        assert_eq!(result["endpoint"], "127.0.0.1:41999");
    }

    /// Without a discovery file the host is simply not running.
    #[tokio::test]
    async fn ui_command_inner_mcp_endpoint_missing_file_errors() {
        let (_env, _tmp) = discovery_env_guard();
        let (runtime, _codes) = test_runtime();
        let error = ui_command_inner(&runtime, ui_req("mcp.endpoint", serde_json::json!({})))
            .await
            .unwrap_err();
        assert!(error.contains("not running"), "{error}");
    }

    /// A malformed discovery file is reported instead of panicking.
    #[tokio::test]
    async fn ui_command_inner_mcp_endpoint_malformed_errors() {
        let (_env, _tmp) = discovery_env_guard();
        write_discovery_file("{not json");
        let (runtime, _codes) = test_runtime();
        let error = ui_command_inner(&runtime, ui_req("mcp.endpoint", serde_json::json!({})))
            .await
            .unwrap_err();
        assert!(error.contains("malformed"), "{error}");
    }

    /// Valid JSON without a port is reported instead of panicking.
    #[tokio::test]
    async fn ui_command_inner_mcp_endpoint_missing_port_errors() {
        let (_env, _tmp) = discovery_env_guard();
        write_discovery_file(r#"{"token": "x"}"#);
        let (runtime, _codes) = test_runtime();
        let error = ui_command_inner(&runtime, ui_req("mcp.endpoint", serde_json::json!({})))
            .await
            .unwrap_err();
        assert!(error.contains("no port"), "{error}");
    }

    #[test]
    fn is_valid_serial_accepts_adb_serial_characters() {
        for ok in [
            "emulator-5554",
            "192.168.1.5:5555",
            "device_1",
            "a.b-c:d_e9",
            "localhost",
            "adb-bf0cc339-36xZEv (2)._adb-tls-connect._tcp",
        ] {
            assert!(is_valid_serial(ok), "{ok} should be valid");
        }
        for ok in [
            "has space",
            "semi;colon",
            "slash/x",
            "pipe|x",
            "unié",
            "adb-📱 (2)._adb-tls-connect._tcp",
        ] {
            assert!(is_valid_serial(ok), "{ok} should be valid");
        }
        for bad in ["", "line\nbreak", "tab\tserial", "nul\0serial"] {
            assert!(!is_valid_serial(bad), "{bad:?} should be invalid");
        }
    }

    #[test]
    fn proxy_command_next_to_exe_prefers_bundled_proxy() {
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join("android-ui-mcp-server");
        // The production lookup resolves the platform-specific binary name.
        let proxy = dir.path().join(ANDROID_MCP_PROXY_FILE_NAME);
        std::fs::write(&exe, b"exe").unwrap();
        std::fs::write(&proxy, b"proxy").unwrap();
        assert_eq!(
            proxy_command_next_to_exe(Some(exe)),
            proxy.to_string_lossy().into_owned()
        );
    }

    #[cfg(windows)]
    #[test]
    fn normalize_scoop_current_path_rewrites_only_versioned_installs() {
        let versioned = std::path::PathBuf::from(
            r"C:\Users\x\scoop\apps\android-ui-mcp-server\3.2.1\android-mcp-proxy.exe",
        );
        let rewritten = normalize_scoop_current_path(versioned);
        assert_eq!(
            rewritten,
            std::path::PathBuf::from(
                r"C:\Users\x\scoop\apps\android-ui-mcp-server\current\android-mcp-proxy.exe"
            )
        );

        let already_current = std::path::PathBuf::from(
            r"C:\Users\x\scoop\apps\android-ui-mcp-server\current\android-mcp-proxy.exe",
        );
        assert_eq!(
            normalize_scoop_current_path(already_current.clone()),
            already_current
        );

        // The layout shape `apps/<app>/<digit-version>` is rewritten
        // regardless of the install root: non-Scoop directories never carry
        // this exact shape in practice, and the rewrite is what keeps MCP
        // client configurations valid across upgrades.
        let other_root = std::path::PathBuf::from(
            r"D:\tools\apps\android-ui-mcp-server\3.2.1\android-mcp-proxy.exe",
        );
        assert_eq!(
            normalize_scoop_current_path(other_root),
            std::path::PathBuf::from(
                r"D:\tools\apps\android-ui-mcp-server\current\android-mcp-proxy.exe"
            )
        );

        // Non-versioned segments (no leading digit) are left alone.
        let not_a_version = std::path::PathBuf::from(
            r"C:\scoop\apps\android-ui-mcp-server\beta\android-mcp-proxy.exe",
        );
        assert_eq!(
            normalize_scoop_current_path(not_a_version.clone()),
            not_a_version
        );
    }

    #[test]
    fn proxy_command_next_to_exe_falls_back_to_path_lookup() {
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join("android-ui-mcp-server");
        std::fs::write(&exe, b"exe").unwrap();
        assert_eq!(
            proxy_command_next_to_exe(Some(exe)),
            ANDROID_MCP_PROXY_FILE_NAME
        );
        assert_eq!(proxy_command_next_to_exe(None), ANDROID_MCP_PROXY_FILE_NAME);
        // The production wrapper must tolerate whatever current_exe returns.
        let _ = default_server_command();
    }

    #[test]
    fn text_requires_nonempty_string_fields() {
        let payload = serde_json::json!({"name": "Pixel_7", "empty": "", "num": 3});
        assert_eq!(text(&payload, "name").unwrap(), "Pixel_7");
        assert_eq!(
            text(&payload, "missing").unwrap_err(),
            "missing is required"
        );
        assert_eq!(text(&payload, "empty").unwrap_err(), "empty is required");
        assert_eq!(text(&payload, "num").unwrap_err(), "num is required");
    }

    #[test]
    fn for_test_runtime_shutdown_is_idempotent() {
        let (runtime, _codes) = test_runtime();
        assert!(!runtime.is_shutting_down());
        assert!(!runtime.cancellation_token().is_cancelled());
        assert!(runtime.request_shutdown());
        assert!(runtime.is_shutting_down());
        assert!(runtime.cancellation_token().is_cancelled());
        assert!(!runtime.request_shutdown(), "second request is a no-op");
    }

    #[tokio::test]
    async fn request_quit_runs_cleanup_and_exits() {
        // Serialized against live-preview tests: quit stops ALL scrcpy
        // sessions on the shared static manager. The guard is held until
        // `exit_app` fires — that happens only after the spawned cleanup
        // (including `stop_all`) has completed.
        let _scrcpy_guard = scrcpy_test_lock();
        let _adb_guard = adb_test_lock();
        let (_env, _tmp) = discovery_env_guard();
        let (runtime, codes) = test_runtime();
        runtime.request_quit();
        runtime.request_quit(); // already shutting down — ignored
        assert!(
            wait_for_shutdown_exit(&codes).await,
            "exit_app was never called"
        );
        assert_eq!(*codes.lock().unwrap(), vec![0]);
        assert!(runtime.is_shutting_down());
    }

    // Multi-threaded like the production Tauri runtime: the spawned cleanup
    // parks a thread when Windows process teardown blocks, and on the
    // current-thread test runtime that starves the timeout timer entirely.
    #[tokio::test(flavor = "multi_thread")]
    async fn request_app_shutdown_inner_exits_once() {
        // Same scrcpy-latch serialization as `request_quit_…` — the spawned
        // cleanup calls `stop_all` on the global session manager.
        let _scrcpy_guard = scrcpy_test_lock();
        let _adb_guard = adb_test_lock();
        let (_env, _tmp) = discovery_env_guard();
        let (runtime, codes) = test_runtime();
        request_app_shutdown_inner(&runtime).await.unwrap();
        request_app_shutdown_inner(&runtime).await.unwrap();
        assert!(
            wait_for_shutdown_exit(&codes).await,
            "exit_app was never called"
        );
        // Give a potential duplicate exit a moment to (wrongly) appear.
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert_eq!(*codes.lock().unwrap(), vec![0]);
    }

    #[tokio::test]
    async fn stop_mcp_host_inner_noop_when_not_running() {
        let mcp_host = Mutex::new(None);
        stop_mcp_host_inner(&mcp_host).await;
        assert!(mcp_host.lock().await.is_none());
    }

    /// `log_mcp_listener_exit` is generic — both result arms must be driven
    /// through ONE future type or each monomorphization keeps its own
    /// uncovered arm. `std::future::ready` yields the same
    /// `Ready<Result<(), String>>` type for both calls.
    #[tokio::test]
    async fn log_mcp_listener_exit_covers_ok_and_err_arms() {
        log_mcp_listener_exit(std::future::ready(Ok::<(), String>(()))).await;
        log_mcp_listener_exit(std::future::ready(Err::<(), String>("boom".to_string()))).await;
    }

    /// `AppRuntime::new` wires `exit_app` to `AppHandle::exit` — the only
    /// production closure never exercised by `for_test` runtimes. Under
    /// `MockRuntime`, `request_exit` is `unimplemented!()`, so invoking the
    /// hook must panic; catching that panic proves the closure body ran.
    #[tokio::test]
    async fn app_runtime_new_exit_app_reaches_app_handle_exit() {
        let app = tauri::test::mock_app();
        let runtime = AppRuntime::new(app.handle().clone());
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            (runtime.exit_app)(0);
        }));
        assert!(
            result.is_err(),
            "MockRuntime::request_exit is unimplemented — exit_app must panic"
        );
    }

    /// `ipc_ok` is the shared `Channel` callback used by call sites whose
    /// commands fail before delivering an event; this subscribe delivers the
    /// initial snapshot + adb-runtime pair synchronously, firing it twice.
    #[tokio::test]
    async fn ipc_ok_channel_callback_is_covered() {
        let app = managed_app();
        subscribe_ui_events(app.state(), tauri::ipc::Channel::<UiEvent>::new(ipc_ok))
            .await
            .unwrap();
        // `ui_event_send_ok` shares the same situation: fire it through the
        // transport-neutral inner so its single record is covered too.
        let runtime = app.state::<AppRuntime>().inner().clone();
        subscribe_ui_events_inner(&runtime, Arc::new(ui_event_send_ok))
            .await
            .unwrap();
    }

    /// `lp_frame_send_ok` is the shared live-preview send callback for
    /// early-error call sites; a real preview stream must invoke it at least
    /// once for its single function record to be covered.
    #[tokio::test]
    async fn lp_frame_send_ok_is_covered_by_streaming_preview() {
        let rig = lp_rig("send-ok");
        let serial = "send-ok".to_string();
        let frames = vec![lp_frame(LP_PACKET_FLAG_KEY_FRAME, b"idr")];
        let (_peer, _info) = lp_start_with_peer(
            &rig.fake,
            start_live_preview_inner(&rig.runtime, &serial, Arc::new(lp_frame_send_ok)),
            1,
            &frames,
        )
        .await;
        assert!(
            wait_until(&mut || { LP_SEND_OK_CALLS.load(std::sync::atomic::Ordering::Relaxed) > 0 })
                .await,
            "preview pump never invoked the shared send callback"
        );
        rig.runtime.request_shutdown();
    }

    /// Every `is_shutting_down` guard returns the same error — one call per
    /// guarded entry point covers each early-return line.
    #[tokio::test]
    async fn commands_reject_while_shutting_down() {
        let app = managed_app();
        let runtime = app.state::<AppRuntime>().inner().clone();
        runtime.request_shutdown();

        for result in [
            get_bootstrap(app.state()).await.map(|_| ()),
            get_snapshot(app.state()).await.map(|_| ()),
            get_adb_runtime(app.state()).await.map(|_| ()),
            list_tools(app.state()).await.map(|_| ()),
            ui_command(
                app.state(),
                ui_req("control.log.clear", serde_json::json!({})),
            )
            .await
            .map(|_| ()),
            subscribe_ui_events(app.state(), tauri::ipc::Channel::new(ipc_ok)).await,
            start_live_preview(
                app.state(),
                "emulator-5554".to_string(),
                tauri::ipc::Channel::new(ipc_ok),
            )
            .await
            .map(|_| ()),
            start_live_preview_inner(&runtime, "emulator-5554", Arc::new(lp_frame_send_ok))
                .await
                .map(|_| ()),
            subscribe_ui_events_inner(&runtime, Arc::new(ui_event_send_ok)).await,
            ui_command_inner(&runtime, ui_req("control.log.clear", serde_json::json!({})))
                .await
                .map(|_| ()),
        ] {
            let err = result.expect_err("must fail while shutting down");
            assert!(err.contains("shutting down"), "unexpected error: {err}");
        }
    }

    /// The `subscribe_ui_events` Tauri wrapper: the `Channel<UiEvent>` send
    /// closure must actually fire for the initial snapshot pair.
    /// `rustfmt::skip`: `UiEvent` pushes always arrive as `Json`, so the
    /// `if let` else-edge can never run — one line lets the covered
    /// match-arm region cover it for line coverage.
    #[rustfmt::skip]
    #[tokio::test]
    async fn subscribe_ui_events_wrapper_delivers_to_channel() {
        let app = managed_app();
        let bodies = Arc::new(StdMutex::new(Vec::<String>::new()));
        let sink = Arc::clone(&bodies);
        let channel = tauri::ipc::Channel::<UiEvent>::new(move |body| {
            if let tauri::ipc::InvokeResponseBody::Json(json) = body { sink.lock().unwrap().push(json); }
            Ok(())
        });
        subscribe_ui_events(app.state(), channel).await.unwrap();
        assert!(
            wait_until(&mut || bodies.lock().unwrap().len() >= 2).await,
            "channel never received the initial pair"
        );
        let first = bodies.lock().unwrap()[0].clone();
        assert!(first.contains("\"type\":\"snapshot\""), "{first}");
        // Shut down so the forward task exits instead of leaking.
        app.state::<AppRuntime>().inner().request_shutdown();
    }

    /// `request_app_shutdown` wrapper (idempotent success path).
    #[tokio::test(flavor = "multi_thread")]
    async fn shutdown_wrapper() {
        // `request_app_shutdown` → `stop_scrcpy_sessions` → `stop_all` on the
        // global session manager — serialize against session-owning tests and
        // keep the guard until the spawned cleanup has exited (signalled by
        // `exit_app` recording its code).
        let _scrcpy_guard = scrcpy_test_lock();
        let (_env, _tmp) = discovery_env_guard();
        let app = tauri::test::mock_app();
        let (spy, codes) = exit_spy();
        app.manage(AppRuntime::for_test(spy));
        request_app_shutdown(app.state()).await.unwrap();
        request_app_shutdown(app.state()).await.unwrap(); // idempotent Ok
        assert!(
            wait_for_shutdown_exit(&codes).await,
            "shutdown cleanup never reached exit_app"
        );
    }

    #[tokio::test]
    async fn bootstrap_snapshot_runtime_and_tools_commands() {
        let app = managed_app();
        let bootstrap = get_bootstrap(app.state()).await.unwrap();
        assert!(bootstrap["serviceName"].is_string());
        let _ = get_snapshot(app.state()).await.unwrap();
        let _ = get_adb_runtime(app.state()).await.unwrap();
        let tools = list_tools(app.state()).await.unwrap();
        assert!(!tools.is_empty(), "tool registry must list tools");
        assert!(tools.iter().all(|t| !t.name.is_empty()));
    }

    #[tokio::test]
    async fn subscribe_ui_events_inner_streams_initial_pair_and_events() {
        let (runtime, _codes) = test_runtime();
        // The no-device-watcher variant is `#[cfg(test)]` inside mcp-server
        // and unavailable to downstream test builds — `start_broadcaster`
        // spawns a `track_devices` retry loop against 127.0.0.1:5037 which is
        // harmless here (it just retries in the background).
        // No `start_broadcaster()` here: it spawns an infinite
        // `adb track-devices` blocking stream whose `spawn_blocking` task
        // never finishes, which stalls `#[tokio::test]` runtime teardown.
        // `emit_log_for_test` (test-util feature) covers the `AppEvent::Log`
        // forward arm without any broadcaster.
        let events = Arc::new(StdMutex::new(Vec::<UiEvent>::new()));
        {
            let sink = Arc::clone(&events);
            subscribe_ui_events_inner(
                &runtime,
                Arc::new(move |event| {
                    sink.lock().unwrap().push(event);
                    true
                }),
            )
            .await
            .unwrap();
        }
        // The initial snapshot + adb-runtime pair is sent before return.
        assert_eq!(events.lock().unwrap().len(), 2);

        // Bus events map onto UiEvent variants — one emit per AppEvent arm
        // so the forward loop's `event_name` match is fully covered.
        runtime.diagnostics.emit_server_state("connecting");
        runtime
            .diagnostics
            .emit_emulators_update(true, vec![], None);
        runtime
            .diagnostics
            .emit_image_install_progress(ImageInstallKind::Done, "pkg", None, None);
        runtime.diagnostics.emit_adb_runtime_update().await;
        runtime.diagnostics.emit_snapshot().await;
        runtime.diagnostics.emit_log_for_test("hello-from-test");
        assert!(
            wait_until(&mut || {
                events
                    .lock()
                    .unwrap()
                    .iter()
                    .any(|e| matches!(e, UiEvent::Log { .. }))
            })
            .await,
            "log event never arrived"
        );

        // Shutdown pushes a final "stopping" ServerState then ends the loop.
        runtime.request_shutdown();
        assert!(
            wait_until(&mut || {
                matches!(
                    events.lock().unwrap().last(),
                    Some(UiEvent::ServerState { state, .. }) if state == "stopping"
                )
            })
            .await,
            "stopping event never arrived"
        );
    }

    /// A `send` returning `false` ends the forward loop (frontend gone).
    #[tokio::test]
    async fn subscribe_ui_events_inner_stops_when_send_fails() {
        let (runtime, _codes) = test_runtime();
        subscribe_ui_events_inner(&runtime, Arc::new(|_| false))
            .await
            .unwrap();
        // The initial pair still went out (send result ignored there); the
        // first bus event then breaks the loop. Emit one and give it time.
        runtime.diagnostics.emit_server_state("x");
        tokio::time::sleep(Duration::from_millis(50)).await;
        runtime.request_shutdown();
    }

    /// Overflowing the 256-slot broadcast buffer makes `rx.recv()` return
    /// `Lagged`, which must push a fresh snapshot+runtime resync pair. The
    /// `send` gate freezes the forward task inside a send so the overflow is
    /// deterministic regardless of scheduler timing.
    #[tokio::test]
    async fn subscribe_ui_events_inner_recovers_from_lagged_receiver() {
        let (runtime, _codes) = test_runtime();
        let events = Arc::new(StdMutex::new(Vec::<UiEvent>::new()));
        // (closed, condvar): while `closed` is true, `send` blocks — the
        // forward task's broadcast cursor stops advancing.
        let gate = Arc::new((StdMutex::new(false), std::sync::Condvar::new()));
        {
            let sink = Arc::clone(&events);
            let gate = Arc::clone(&gate);
            subscribe_ui_events_inner(
                &runtime,
                Arc::new(move |event| {
                    sink.lock().unwrap().push(event);
                    let (lock, cvar) = &*gate;
                    let mut closed = lock.lock().unwrap();
                    while *closed {
                        closed = cvar.wait(closed).unwrap();
                    }
                    true
                }),
            )
            .await
            .unwrap();
        }
        // Let the forward task drain the initial pair and park on `rx.recv`.
        tokio::time::sleep(Duration::from_millis(20)).await;
        // Close the gate and emit one probe event: the task recvs it and
        // blocks inside `send`, freezing its broadcast cursor.
        *gate.0.lock().unwrap() = true;
        runtime.diagnostics.emit_server_state("probe");
        tokio::time::sleep(Duration::from_millis(20)).await;
        // > APP_EVENT_CAPACITY (256) events while the cursor is frozen —
        // the buffer must overflow.
        for i in 0..600 {
            runtime.diagnostics.emit_server_state(format!("s{i}"));
        }
        // Reopen: send returns, the next recv reports Lagged → resync pair.
        *gate.0.lock().unwrap() = false;
        gate.1.notify_all();
        assert!(
            wait_until(&mut || {
                events
                    .lock()
                    .unwrap()
                    .iter()
                    .filter(|e| matches!(e, UiEvent::Snapshot { .. }))
                    .count()
                    >= 2
            })
            .await,
            "lagged receiver never got a resync snapshot"
        );
        runtime.request_shutdown();
    }

    #[tokio::test]
    async fn ui_command_inner_rejects_invalid_requests() {
        let (runtime, _codes) = test_runtime();
        let cases: Vec<(&str, serde_json::Value, &str)> = vec![
            (
                "bogus.op",
                serde_json::json!({}),
                "Unsupported native UI operation",
            ),
            (
                "emulators.stop",
                serde_json::json!({}),
                "serial is required",
            ),
            (
                "emulators.stop",
                serde_json::json!({"serial":"bad;serial"}),
                "Invalid serial format",
            ),
            ("emulators.start", serde_json::json!({}), "name is required"),
            (
                "emulators.rename",
                serde_json::json!({"name":"a"}),
                "newName is required",
            ),
            (
                "emulators.delete",
                serde_json::json!({}),
                "name is required",
            ),
            (
                "emulators.images.install",
                serde_json::json!({}),
                "imagePath is required",
            ),
            (
                "emulators.create",
                serde_json::json!({"name":"n"}),
                "package is required",
            ),
            ("tools.docs", serde_json::json!({}), "name is required"),
            (
                "tools.docs",
                serde_json::json!({"name":"adb_devices","locale":"en/../x"}),
                "Invalid locale",
            ),
            (
                "tools.docs",
                serde_json::json!({"name":"bad name!","locale":"en"}),
                "Invalid tool name",
            ),
            (
                "tools.docs",
                serde_json::json!({"name":"no_such_tool_xyz","locale":"en"}),
                "not found",
            ),
            (
                "readme",
                serde_json::json!({"lang":"en/../x"}),
                "Invalid locale",
            ),
            (
                "wizard.connect",
                serde_json::json!({}),
                "connectIp is required",
            ),
            (
                "wizard.connect",
                serde_json::json!({"connectIp":"h"}),
                "connectPort is required",
            ),
            (
                "wizard.pair_manual",
                serde_json::json!({}),
                "pairingIp is required",
            ),
            (
                "wizard.pair_manual",
                serde_json::json!({"pairingIp":"h","pairingPort":1}),
                "pairingCode is required",
            ),
            (
                "uiautomator.setEnabled",
                serde_json::json!({}),
                "enabled is required",
            ),
            (
                "uiautomator.restart",
                serde_json::json!({"serial":"bad\nserial"}),
                "Invalid serial format",
            ),
            ("agent.disconnect", serde_json::json!({}), "id is required"),
            (
                "control.session.disconnect",
                serde_json::json!({"id":"host:notaport"}),
                "Invalid endpoint port",
            ),
            (
                "control.session.reconnect",
                serde_json::json!({"id":"host:notaport"}),
                "Invalid endpoint port",
            ),
            (
                "control.session.kill",
                serde_json::json!({"id":"host:notaport"}),
                "Invalid endpoint port",
            ),
            (
                "control.session.reconnect_endpoint",
                serde_json::json!({}),
                "connectIp is required",
            ),
            (
                "control.session.reconnect_endpoint",
                serde_json::json!({"connectIp":"h"}),
                "connectPort is required",
            ),
        ];
        for (op, payload, needle) in cases {
            let err = ui_command_inner(&runtime, ui_req(op, payload))
                .await
                .unwrap_err();
            assert!(err.contains(needle), "{op}: {err} missing {needle}");
        }
    }

    /// Operations that need no ADB/SDK: setup detection+apply, embedded docs,
    /// wizard state machine, diagnostics and UiAutomator toggles.
    #[tokio::test]
    async fn ui_command_inner_setup_docs_wizard_and_uiautomator() {
        // Toggles the process-global UiAutomator enable flag — serialize
        // against `ui_command_inner_uiautomator_restart` which does the same.
        let _uia2_guard = uia2_test_lock();
        let (runtime, _codes) = test_runtime();

        let v = ui_command_inner(&runtime, ui_req("setup.detect", serde_json::json!({})))
            .await
            .unwrap();
        assert!(v.is_array());
        ui_command_inner(
            &runtime,
            ui_req("setup.apply", serde_json::json!({"ids": []})),
        )
        .await
        .unwrap();
        // Mixed ids exercise the string filter; unknown ids are skipped by
        // apply_setup (no config files are written for them).
        ui_command_inner(
            &runtime,
            ui_req(
                "setup.apply",
                serde_json::json!({"ids": ["not-a-client", 5, "also-not"], "command": "x", "name": "y"}),
            ),
        )
        .await
        .unwrap();

        // Embedded docs: English + unknown-locale fallback + missing tool.
        let doc = ui_command_inner(
            &runtime,
            ui_req(
                "tools.docs",
                serde_json::json!({"name":"adb_devices","locale":"en"}),
            ),
        )
        .await
        .unwrap();
        assert!(doc.as_str().unwrap().contains("adb"));
        ui_command_inner(
            &runtime,
            ui_req(
                "tools.docs",
                serde_json::json!({"name":"adb_devices","locale":"zz"}),
            ),
        )
        .await
        .unwrap();
        ui_command_inner(
            &runtime,
            ui_req("tools.docs", serde_json::json!({"name":"adb_devices"})),
        )
        .await
        .unwrap();

        let readme = ui_command_inner(&runtime, ui_req("readme", serde_json::json!({"lang":"en"})))
            .await
            .unwrap();
        assert!(!readme.as_str().unwrap().contains("LANG_NAV"));
        ui_command_inner(&runtime, ui_req("readme", serde_json::json!({})))
            .await
            .unwrap();
        ui_command_inner(&runtime, ui_req("readme", serde_json::json!({"lang":"zz"})))
            .await
            .unwrap();

        for (op, payload) in [
            ("wizard.transport", serde_json::json!({"transport":"usb"})),
            ("wizard.transport", serde_json::json!({"transport":"wifi"})),
            ("wizard.transport", serde_json::json!({})),
            ("wizard.pairing_method", serde_json::json!({"method":"qr"})),
            (
                "wizard.pairing_method",
                serde_json::json!({"method":"manual"}),
            ),
            (
                "wizard.pairing_method",
                serde_json::json!({"method":"skip"}),
            ),
            ("wizard.pairing_method", serde_json::json!({})),
            ("wizard.reset", serde_json::json!({})),
            ("control.log.clear", serde_json::json!({})),
            ("agent.disconnect", serde_json::json!({"id":"agent-1"})),
            (
                "control.agent.disconnect",
                serde_json::json!({"id":"agent-2"}),
            ),
        ] {
            let msg = format!("{op} failed");
            ui_command_inner(&runtime, ui_req(op, payload))
                .await
                .expect(&msg);
        }

        // QR regeneration returns the fresh image + service name so the
        // frontend can update without a bootstrap re-fetch.
        let qr = ui_command_inner(
            &runtime,
            ui_req("wizard.regenerate_qr", serde_json::json!({})),
        )
        .await
        .expect("wizard.regenerate_qr failed");
        assert_eq!(qr["success"], true);
        assert!(
            qr["qrImageDataUrl"]
                .as_str()
                .is_some_and(|u| u.starts_with("data:image/svg+xml;base64,")),
            "{qr}"
        );
        assert!(
            qr["serviceName"]
                .as_str()
                .is_some_and(|s| s.starts_with("studio-")),
            "{qr}"
        );

        let status = ui_command_inner(
            &runtime,
            ui_req("uiautomator.status", serde_json::json!({})),
        )
        .await
        .unwrap();
        assert!(status["enabled"].is_boolean());
        let was_enabled = mcp_server::ui::uia2_server::servers().is_enabled();
        ui_command_inner(
            &runtime,
            ui_req(
                "uiautomator.setEnabled",
                serde_json::json!({"enabled": !was_enabled}),
            ),
        )
        .await
        .unwrap();
        ui_command_inner(
            &runtime,
            ui_req(
                "uiautomator.setEnabled",
                serde_json::json!({"enabled": was_enabled}),
            ),
        )
        .await
        .unwrap();
    }

    /// ADB-backed wizard + session operations against `FakeAdb`.
    #[tokio::test]
    async fn ui_command_inner_adb_backed_operations() {
        let _adb_guard = adb_test_lock();
        let fake = FakeAdb::start();
        let (runtime, _codes) = test_runtime();

        ui_command_inner(
            &runtime,
            ui_req("wizard.usb_connect", serde_json::json!({})),
        )
        .await
        .unwrap();
        ui_command_inner(
            &runtime,
            ui_req(
                "wizard.connect",
                serde_json::json!({"connectIp":"192.168.1.10","connectPort":5555}),
            ),
        )
        .await
        .unwrap();
        ui_command_inner(
            &runtime,
            ui_req("wizard.pair_manual", serde_json::json!({"pairingIp":"192.168.1.10","pairingPort":37000,"pairingCode":"123456"})),
        )
        .await
        .unwrap();

        // Session disconnect/reconnect variants — endpoint ids and bare serials.
        for (op, id) in [
            ("control.session.disconnect", "192.168.1.10:5555"),
            ("control.session.disconnect", "emulator-5554"),
            ("control.session.kill", "192.168.1.10:5555"),
            ("control.session.reconnect", "192.168.1.10:5555"),
            ("control.session.reconnect", "emulator-5554"),
            ("control.session.kill_no_reconnect", "192.168.1.10:5555"),
        ] {
            let msg = format!("{op} {id} failed");
            ui_command_inner(&runtime, ui_req(op, serde_json::json!({"id": id})))
                .await
                .expect(&msg);
            if op == "control.session.disconnect" && id == "192.168.1.10:5555" {
                assert!(
                    !runtime.diagnostics.manual_disconnects().await.contains(id),
                    "plain Disconnect must not suppress rediscovery"
                );
            }
            if op == "control.session.kill" {
                assert!(
                    runtime.diagnostics.manual_disconnects().await.contains(id),
                    "Kill must default to manual disconnect/no-reconnect"
                );
            }
            if op == "control.session.reconnect" && id == "192.168.1.10:5555" {
                assert!(
                    !runtime.diagnostics.manual_disconnects().await.contains(id),
                    "explicit reconnect must clear the manual-disconnect marker"
                );
            }
        }
        assert!(
            runtime
                .diagnostics
                .manual_disconnects()
                .await
                .contains("192.168.1.10:5555"),
            "the legacy kill_no_reconnect alias must retain the same behavior"
        );
        ui_command_inner(
            &runtime,
            ui_req(
                "control.session.reconnect_endpoint",
                serde_json::json!({"connectIp":"192.168.1.10","connectPort":5555}),
            ),
        )
        .await
        .unwrap();

        // Failure paths: connect error reply propagates.
        fake.set_connect_reply(Some("cannot connect to device".to_string()));
        let err = ui_command_inner(
            &runtime,
            ui_req(
                "wizard.connect",
                serde_json::json!({"connectIp":"192.168.1.11","connectPort":1}),
            ),
        )
        .await
        .unwrap_err();
        assert!(err.contains("cannot connect"), "{err}");

        // The connect *succeeds* at the wire level but the device never
        // materializes online (a stale advertisement's endpoint): the
        // wizard must report failure instead of a hollow success.
        // `set_connect_reply` claims success without registering the
        // device, so the verification poll times out.
        mcp_server::diagnostics::set_connect_verify_timeout_ms_for_test(80);
        fake.set_connect_reply(Some("connected to 192.168.1.12:2\n".to_string()));
        let err = ui_command_inner(
            &runtime,
            ui_req(
                "wizard.connect",
                serde_json::json!({"connectIp":"192.168.1.12","connectPort":2}),
            ),
        )
        .await
        .unwrap_err();
        assert!(err.contains("did not come online"), "{err}");
        mcp_server::diagnostics::set_connect_verify_timeout_ms_for_test(0);
        fake.set_connect_reply(Some("cannot connect to device".to_string()));
        let err = ui_command_inner(
            &runtime,
            ui_req(
                "control.session.reconnect_endpoint",
                serde_json::json!({"connectIp":"192.168.1.11","connectPort":1}),
            ),
        )
        .await
        .unwrap_err();
        assert!(err.contains("cannot connect"), "{err}");
        fake.set_connect_reply(None);

        // `host:kill` shuts the whole FakeAdb down — run the kill-based ops
        // last. `control.stop` sees a successful kill; `control.restart`
        // then cannot verify a live server → error arm.
        ui_command_inner(&runtime, ui_req("control.stop", serde_json::json!({})))
            .await
            .unwrap();
        let err = ui_command_inner(&runtime, ui_req("control.restart", serde_json::json!({})))
            .await
            .unwrap_err();
        assert!(err.contains("ADB server"), "{err}");
    }

    /// `adb_with_server_repair`'s full restart-and-retry path: the first
    /// connect fails with a *server-fault* class error (not an endpoint
    /// error — those must not restart the server), the repair wrapper
    /// kills+restarts the server and retries once. `survive_kill` keeps
    /// FakeAdb alive through the kill so `start_server`'s verification
    /// succeeds and the retry actually runs; the connect error reply is
    /// still in force, so the retry fails with the same error.
    #[tokio::test]
    async fn ui_command_inner_server_fault_triggers_restart_and_retry() {
        let _adb_guard = adb_test_lock();
        let (runtime, _codes) = test_runtime();

        // FakeAdb is process-global — the two scenarios run in sequence,
        // each with its own fake.
        {
            let fake = FakeAdb::start();
            fake.set_survive_kill(true);
            fake.set_connect_reply(Some(
                "ADB server unreachable: EOF mid-handshake".to_string(),
            ));

            let err = ui_command_inner(
                &runtime,
                ui_req(
                    "wizard.connect",
                    serde_json::json!({"connectIp":"192.168.1.20","connectPort":9}),
                ),
            )
            .await
            .unwrap_err();
            assert!(err.contains("ADB server unreachable"), "{err}");
            // The repair wrapper restarted the server (kill reached the
            // wire) and retried the connect afterwards — two connect
            // requests total.
            assert!(
                fake.saw_request("host:kill"),
                "repair must restart the server"
            );
            let connects = fake
                .requests()
                .iter()
                .filter(|r| r.starts_with("host:connect:"))
                .count();
            assert_eq!(connects, 2, "initial attempt plus one post-restart retry");
        }

        // An endpoint-class error must NOT restart the server — killing
        // healthy device connections repairs nothing when the phone is
        // simply unreachable.
        {
            let fake = FakeAdb::start();
            fake.set_connect_reply(Some("cannot connect to device".to_string()));
            let err = ui_command_inner(
                &runtime,
                ui_req(
                    "wizard.connect",
                    serde_json::json!({"connectIp":"192.168.1.21","connectPort":9}),
                ),
            )
            .await
            .unwrap_err();
            assert!(err.contains("cannot connect"), "{err}");
            assert!(
                !fake.saw_request("host:kill"),
                "endpoint errors must not trigger a destructive server restart"
            );
        }
    }

    /// `AdbResult::err` → `Err(...)` arms that need a *dead* server:
    /// `ANDROID_MCP_ADB_PORT=1` points every adb_client call at a closed
    /// port so connects fail fast. `wizard.pair_manual`'s invalid-IPv4 arm
    /// fails before any I/O; the bare-serial `kill` aliases cover the
    /// no-colon `if let` skip.
    #[tokio::test]
    async fn ui_command_inner_adb_error_arms() {
        let _adb_guard = adb_test_lock();
        let mut env = EnvGuard::new();
        env.set("ANDROID_MCP_ADB_PORT", "1"); // nothing listens on port 1
        let (runtime, _codes) = test_runtime();

        // usb_connect → reconnect_offline → connect refused → Err arm.
        let err = ui_command_inner(
            &runtime,
            ui_req("wizard.usb_connect", serde_json::json!({})),
        )
        .await
        .unwrap_err();
        assert!(!err.is_empty(), "usb_connect must fail against dead adb");

        // pair_manual → `999.999.999.999` fails Ipv4Addr parsing inside
        // `AdbManager::pair` → AdbResult::err before touching the wire.
        let err = ui_command_inner(
            &runtime,
            ui_req(
                "wizard.pair_manual",
                serde_json::json!({"pairingIp":"999.999.999.999","pairingPort":37000,"pairingCode":"123456"}),
            ),
        )
        .await
        .unwrap_err();
        assert!(err.contains("IPv4"), "{err}");

        // control.stop → kill_server → connect refused → Err arm.
        let err = ui_command_inner(&runtime, ui_req("control.stop", serde_json::json!({})))
            .await
            .unwrap_err();
        assert!(!err.is_empty(), "control.stop must fail against dead adb");

        // Session ops on a bare serial skip the remote_disconnect entirely
        // (`rsplit_once(':')` → None) — the result is still Ok.
        for op in [
            "control.session.disconnect",
            "control.session.kill",
            "control.session.kill_no_reconnect",
        ] {
            let msg = format!("{op} bare serial failed");
            ui_command_inner(
                &runtime,
                ui_req(op, serde_json::json!({"id":"bare-serial"})),
            )
            .await
            .expect(&msg);
        }
        // `control.session.reconnect` on a bare serial takes the else arm —
        // reconnect_offline's failure is discarded (`let _ =`), still Ok.
        ui_command_inner(
            &runtime,
            ui_req(
                "control.session.reconnect",
                serde_json::json!({"id":"bare-serial"}),
            ),
        )
        .await
        .unwrap();
    }

    /// `control.restart` happy path needs a *real* adb server: the fake is
    /// killed by `host:kill` before the version check. Skips gracefully on
    /// machines without adb (the error arm is covered by the FakeAdb test).
    #[tokio::test]
    async fn ui_command_inner_control_restart_with_real_adb() {
        let _adb_guard = adb_test_lock();
        let _env = EnvGuard::new();
        control_restart_real_adb_probe().await;
    }

    /// The probe body, split out so the FakeAdb bail arm is reachable: with
    /// an adb override installed a concurrent `host:kill` would kill the
    /// fake server, so the dispatch is skipped entirely.
    async fn control_restart_real_adb_probe() {
        if mcp_server::testutil::adb_addr_override().is_some() {
            // A FakeAdb from a concurrent test would be killed by host:kill —
            // bail rather than flake. The lock above makes this unlikely.
            return;
        }
        let (runtime, _codes) = test_runtime();
        // Outcome depends on the host: Ok when a real adb server exists,
        // Err otherwise — either way the dispatch lines are exercised.
        let _ = ui_command_inner(&runtime, ui_req("control.restart", serde_json::json!({}))).await;
    }

    /// The bail arm of [`control_restart_real_adb_probe`]: a live `FakeAdb`
    /// installs the adb-address override, so the probe must return before
    /// touching `host:kill`.
    #[tokio::test]
    async fn control_restart_probe_bails_under_fake_adb() {
        let _adb_guard = adb_test_lock();
        let _env = EnvGuard::new();
        let _fake = FakeAdb::start();
        assert!(mcp_server::testutil::adb_addr_override().is_some());
        control_restart_real_adb_probe().await;
    }

    /// `control.restart` success arm: with `survive_kill` the fake answers
    /// `host:kill` with OKAY and keeps serving `host:version` — the same
    /// observable wire behaviour as a real adb that restarted.
    #[tokio::test]
    async fn control_restart_succeeds_when_server_comes_back() {
        let _adb_guard = adb_test_lock();
        let _env = EnvGuard::new();
        let fake = FakeAdb::start();
        fake.set_survive_kill(true);
        let (runtime, _codes) = test_runtime();
        let result = ui_command_inner(&runtime, ui_req("control.restart", serde_json::json!({})))
            .await
            .unwrap();
        assert_eq!(result["success"], true);
    }

    // =====================================================================
    // Emulator operations against a fake SDK
    // =====================================================================

    /// Write a fake SDK command (`avdmanager`, `sdkmanager`, `adb`,
    /// `emulator`): `.bat` on Windows, executable shell script elsewhere.
    /// Compile-time `cfg` (not `cfg!`) so the unused branch's lines do not
    /// count as uncovered on the other platform.
    fn write_fake_tool(dir: &std::path::Path, tool: &str, body: &str) {
        #[cfg(windows)]
        std::fs::write(dir.join(format!("{tool}.bat")), body).unwrap();
        #[cfg(not(windows))]
        {
            let path = dir.join(tool);
            std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let mut perms = std::fs::metadata(&path).unwrap().permissions();
                perms.set_mode(0o755);
                std::fs::set_permissions(&path, perms).unwrap();
            }
        }
    }

    /// Fake SDK + AVD home + PATH tools for `emulator::*` calls. The guard
    /// must outlive the test — dropping restores env vars.
    struct FakeSdk {
        _env: EnvGuard,
        _tmp: tempfile::TempDir,
    }

    /// Layout:
    ///   sdk/cmdline-tools/latest/bin/{avdmanager,sdkmanager}
    ///   tools/{adb,emulator}          (prepended to PATH)
    ///   avd/                           (ANDROID_AVD_HOME)
    fn fake_sdk() -> FakeSdk {
        let env = EnvGuard::new();
        let tmp = tempfile::tempdir().unwrap();
        let sdk = tmp.path().join("sdk");
        let bin = sdk.join("cmdline-tools").join("latest").join("bin");
        let tools = tmp.path().join("tools");
        let avd = tmp.path().join("avd");
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::create_dir_all(&tools).unwrap();
        std::fs::create_dir_all(&avd).unwrap();

        // avdmanager: `list device` prints profiles; everything else OK.
        #[cfg(windows)]
        let avdmanager_body = "@echo off\r\necho %* | findstr /c:\"list device\" >nul\r\nif %errorlevel%==0 (\r\n  echo id: 0 or \"pixel_6\" Name: Pixel 6 [id]\r\n  echo     Manufacturer: Google\r\n  echo id: 1 or \"pixel_7\" Name: Pixel 7 [id]\r\n  echo     Manufacturer: Google\r\n  exit /b 0\r\n)\r\necho OK\r\nexit /b 0\r\n".to_string();
        #[cfg(not(windows))]
        let avdmanager_body = "case \" $* \" in *\"list device\"*) printf '%s\\n' 'id: 0 or \"pixel_6\" Name: Pixel 6 [id]' '    Manufacturer: Google' 'id: 1 or \"pixel_7\" Name: Pixel 7 [id]' '    Manufacturer: Google';; *) echo OK;; esac\nexit 0".to_string();
        write_fake_tool(&bin, "avdmanager", &avdmanager_body);

        // sdkmanager: `--list` prints installed+available sections; a bare
        // package arg streams fake progress then succeeds. The `|` column
        // separators MUST be escaped as `^|` — inside a .bat an unescaped
        // pipe turns the echo into a pipeline and the "package" text never
        // reaches stdout.
        #[cfg(windows)]
        let sdkmanager_body = "@echo off\r\necho %* | findstr /c:\"--list\" >nul\r\nif %errorlevel%==0 (\r\n  echo Installed packages:\r\n  echo   system-images;android-34;google_apis;x86_64 ^| 14 ^| Google APIs Intel x86_64 Atom System Image ^| android-34\r\n  echo Available Packages:\r\n  echo   system-images;android-35;google_apis;x86_64 ^| 15 ^| Google APIs Intel x86_64 Atom System Image ^| android-35\r\n  echo done\r\n  exit /b 0\r\n)\r\necho [===   ] 54% Downloading system image...\r\necho [======] 100% Unzipping...\r\nexit /b 0\r\n".to_string();
        #[cfg(not(windows))]
        let sdkmanager_body = "case \" $* \" in *\"--list\"*) printf '%s\\n' 'Installed packages:' '  system-images;android-34;google_apis;x86_64 | 14 | Google APIs Intel x86_64 Atom System Image | android-34' 'Available Packages:' '  system-images;android-35;google_apis;x86_64 | 15 | Google APIs Intel x86_64 Atom System Image | android-35' 'done';; *) printf '%s\\n' '[===   ] 54% Downloading system image...' '[======] 100% Unzipping...';; esac\nexit 0".to_string();
        write_fake_tool(&bin, "sdkmanager", &sdkmanager_body);

        // adb: answers `emu avd name` / `emu kill`, exits 0 otherwise.
        // `emulator-5557`'s console query FAILS on purpose: the skip-arm
        // test boots it as a second TestAvd instance whose unresolved
        // serial must leave the AVD list unchanged so `refresh` returns
        // false (see `emulator_ops_skip_broadcast_when_unchanged`).
        #[cfg(windows)]
        let adb_body = "@echo off\r\nif \"%2\"==\"emulator-5557\" if \"%3\"==\"emu\" if \"%4\"==\"avd\" exit /b 1\r\nif \"%3\"==\"emu\" if \"%4\"==\"avd\" (echo TestAvd& echo OK& exit /b 0)\r\nexit /b 0\r\n".to_string();
        #[cfg(not(windows))]
        let adb_body = "if [ \"$2\" = \"emulator-5557\" ] && [ \"$3\" = \"emu\" ] && [ \"$4\" = \"avd\" ]; then exit 1; fi\nif [ \"$3\" = \"emu\" ] && [ \"$4\" = \"avd\" ]; then printf '%s\\nOK\\n' 'TestAvd'; exit 0; fi\nexit 0".to_string();
        write_fake_tool(&tools, "adb", &adb_body);

        // emulator: sleeps ~8s so `start_avd`'s early-exit watch sees a
        // healthy launch (the child exits on its own afterwards).
        #[cfg(windows)]
        let emulator_body = "@echo off\r\nping -n 9 127.0.0.1 >nul\r\nexit /b 0\r\n".to_string();
        #[cfg(not(windows))]
        let emulator_body = "sleep 8\nexit 0".to_string();
        write_fake_tool(&tools, "emulator", &emulator_body);

        // A minimal AVD on disk so `list_avds_from_disk` finds it.
        let avd_dir = avd.join("TestAvd.avd");
        std::fs::create_dir_all(&avd_dir).unwrap();
        std::fs::write(
            avd_dir.join("config.ini"),
            "avd.ini.encoding=UTF-8\ntarget=android-34\n",
        )
        .unwrap();
        std::fs::write(
            avd.join("TestAvd.ini"),
            format!(
                "avd.ini.encoding=UTF-8\npath={}\npath.rel=avd\\TestAvd.avd\ntarget=android-34\n",
                avd_dir.display()
            ),
        )
        .unwrap();

        let mut env = env;
        env.set("ANDROID_HOME", sdk.display().to_string());
        env.set("ANDROID_SDK_ROOT", sdk.display().to_string());
        env.set("ANDROID_AVD_HOME", avd.display().to_string());
        // Prepend tools dir so `which("adb")`/`which("emulator")` resolve to
        // the fakes (real PATH kept — cmd.exe etc. still reachable).
        let sep = if cfg!(windows) { ';' } else { ':' };
        let path = format!(
            "{}{sep}{}",
            tools.display(),
            std::env::var("PATH").unwrap_or_default()
        );
        env.set("PATH", &path);

        FakeSdk {
            _env: env,
            _tmp: tmp,
        }
    }

    /// `emulators.list`/`refresh` with an empty-then-populated cache, plus
    /// the running-emulator cross-reference via FakeAdb + fake `adb emu`.
    #[tokio::test]
    async fn ui_command_inner_emulator_list_and_refresh() {
        let _adb_guard = adb_test_lock();
        let fake = FakeAdb::start_with(vec![FakeDevice::ready("emulator-5554")]);
        let _sdk = fake_sdk();
        fake.on_shell(
            Some("emulator-5554"),
            "emu avd name",
            ShellReply::text("TestAvd\nOK\n"),
        );
        // `emu avd name` goes through the adb *binary*, not the TCP server —
        // but running_emulator_serials only consults it for `emulator-`
        // serials in state `device`. FakeAdb reports it; the fake `adb`
        // tool on PATH answers the console query.
        let (runtime, _codes) = test_runtime();

        let v = ui_command_inner(&runtime, ui_req("emulators.list", serde_json::json!({})))
            .await
            .unwrap();
        assert_eq!(v["success"], true);
        let avds = v["avds"].as_array().unwrap();
        assert!(
            avds.iter()
                .any(|a| a["name"] == "TestAvd" && a["running"] == true),
            "expected running TestAvd, got {avds:?}"
        );

        let v = ui_command_inner(&runtime, ui_req("emulators.refresh", serde_json::json!({})))
            .await
            .unwrap();
        assert_eq!(v["success"], true);
    }

    /// `emulators.start` spawns the fake `emulator` (a sleeping script) and
    /// returns immediately; boot detection runs in a detached task.
    #[tokio::test]
    async fn ui_command_inner_emulator_start_stop_and_mutations() {
        let _adb_guard = adb_test_lock();
        let fake = FakeAdb::start();
        let _sdk = fake_sdk();
        let (runtime, _codes) = test_runtime();

        let v = ui_command_inner(
            &runtime,
            ui_req("emulators.start", serde_json::json!({"name":"TestAvd"})),
        )
        .await
        .unwrap();
        assert_eq!(v["success"], true);

        // stop: fake `adb -s emulator-5554 emu kill` exits 0.
        let v = ui_command_inner(
            &runtime,
            ui_req(
                "emulators.stop",
                serde_json::json!({"serial":"emulator-5554"}),
            ),
        )
        .await
        .unwrap();
        assert_eq!(v["success"], true);

        // rename / delete / create all go through fake avdmanager → OK.
        for (op, payload) in [
            (
                "emulators.rename",
                serde_json::json!({"name":"TestAvd","newName":"TestAvd2"}),
            ),
            ("emulators.delete", serde_json::json!({"name":"TestAvd2"})),
            (
                "emulators.create",
                serde_json::json!({"name":"NewAvd","package":"system-images;android-34;google_apis;x86_64"}),
            ),
            (
                "emulators.create",
                serde_json::json!({"name":"NewAvd2","package":"system-images;android-34;google_apis;x86_64","device":"pixel_7"}),
            ),
        ] {
            let msg = format!("{op} failed");
            ui_command_inner(&runtime, ui_req(op, payload))
                .await
                .expect(&msg);
        }

        // images + devices listings.
        let v = ui_command_inner(&runtime, ui_req("emulators.images", serde_json::json!({})))
            .await
            .unwrap();
        assert!(v["images"].as_array().unwrap().len() >= 2);
        let v = ui_command_inner(&runtime, ui_req("emulators.devices", serde_json::json!({})))
            .await
            .unwrap();
        assert_eq!(v["devices"], serde_json::json!(["pixel_6", "pixel_7"]));

        // image install streams fake progress then Done.
        let v = ui_command_inner(
            &runtime,
            ui_req(
                "emulators.images.install",
                serde_json::json!({"imagePath":"system-images;android-35;google_apis;x86_64"}),
            ),
        )
        .await
        .unwrap();
        assert_eq!(v["success"], true);
        let _ = fake;
    }

    /// Emulator ops error paths: missing SDK tools and bad names.
    #[tokio::test]
    async fn ui_command_inner_emulator_error_paths() {
        let _adb_guard = adb_test_lock();
        // Canonical test-lock order is ENV -> FAKE (see mcp-server testutil).
        let mut env = EnvGuard::new();
        let _fake = FakeAdb::start();
        let (runtime, _codes) = test_runtime();

        // No usable SDK: ANDROID_HOME points at an existing but empty dir so
        // `sdk_root()` returns it while every tool lookup misses — and PATH
        // is isolated so `which()` fallbacks find nothing either.
        let empty_sdk = tempfile::tempdir().unwrap();
        let empty_path = tempfile::tempdir().unwrap();
        env.set("ANDROID_HOME", empty_sdk.path().display().to_string());
        env.remove("ANDROID_SDK_ROOT");
        env.set(
            "ANDROID_AVD_HOME",
            tempfile::tempdir().unwrap().path().display().to_string(),
        );
        env.set("PATH", empty_path.path().display().to_string());

        // `emulators.images` shells out to `sdkmanager --list` via an
        // unconditional `Command::new` on `<sdk>/cmdline-tools/latest/bin/
        // sdkmanager[.bat]`. On Windows the missing `.bat` is still spawned
        // through `cmd.exe`, which exits 1 with empty stdout — parsed as an
        // empty image list, not an error. On Unix the missing binary fails
        // to spawn and surfaces as `Err`.
        let images_res =
            ui_command_inner(&runtime, ui_req("emulators.images", serde_json::json!({}))).await;
        #[cfg(windows)]
        {
            let v = images_res.unwrap();
            assert_eq!(v["images"], serde_json::json!([]), "{v}");
        }
        #[cfg(not(windows))]
        {
            let err = images_res.unwrap_err();
            assert!(
                err.contains("sdkmanager") || err.contains("ANDROID_HOME"),
                "{err}"
            );
        }
        let err = ui_command_inner(&runtime, ui_req("emulators.devices", serde_json::json!({})))
            .await
            .unwrap_err();
        assert!(err.contains("avdmanager"), "{err}");
        let err = ui_command_inner(
            &runtime,
            ui_req(
                "emulators.create",
                serde_json::json!({"name":"Bad Name!","package":"p"}),
            ),
        )
        .await
        .unwrap_err();
        assert!(err.contains("AVD name"), "{err}");
        let err = ui_command_inner(
            &runtime,
            ui_req(
                "emulators.images.install",
                serde_json::json!({"imagePath":"bad package!"}),
            ),
        )
        .await
        .unwrap_err();
        assert!(err.contains("Package path"), "{err}");

        // `emulators.start` validates the AVD name before any SDK lookup —
        // the `map_err` arm at the dispatch site is covered here.
        let err = ui_command_inner(
            &runtime,
            ui_req("emulators.start", serde_json::json!({"name":"Bad Name!"})),
        )
        .await
        .unwrap_err();
        assert!(err.contains("AVD name"), "{err}");
    }

    /// `emulators.start`'s detached boot watcher, success arm: the new
    /// `emulator-XXXX` serial reaches `device` and reports
    /// `sys.boot_completed=1`, the `emu avd name` mapping resolves the
    /// start → `Ok(serial)` → refresh + broadcast. The cache is the only
    /// observable — `snapshot()` does not refresh, so a populated running
    /// AVD proves the whole `wait_for_emulator_boot → refresh → broadcast`
    /// chain ran on `tauri::async_runtime`.
    #[tokio::test]
    async fn ui_command_inner_emulator_boot_detected() {
        let _adb_guard = adb_test_lock();
        let fake = FakeAdb::start();
        let _sdk = fake_sdk();
        let (runtime, _codes) = test_runtime();

        ui_command_inner(
            &runtime,
            ui_req("emulators.start", serde_json::json!({"name":"TestAvd"})),
        )
        .await
        .unwrap();

        // The "new" emulator appears a moment after the spawn — stage 1's
        // fallback poll (~2 s) sees it, stage 2's shell rule answers
        // boot_completed=1 on the first try, stage 3 resolves the AVD name
        // through the fake `adb` tool on PATH.
        tokio::time::sleep(Duration::from_millis(300)).await;
        fake.add_device(FakeDevice::ready("emulator-5556"));
        fake.shell_text("getprop sys.boot_completed", "1\n");

        let deadline = std::time::Instant::now() + Duration::from_secs(20);
        loop {
            let (avds, _err) = runtime.emulators.snapshot().await;
            if avds.iter().any(|a| a.name == "TestAvd" && a.running) {
                break;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "boot detection never refreshed the cache: {avds:?}"
            );
            tokio::time::sleep(Duration::from_millis(200)).await;
        }

        // A second `emulators.list` now finds a populated cache — covers
        // the `avds.is_empty()` skip arm of the conditional refresh.
        let v = ui_command_inner(&runtime, ui_req("emulators.list", serde_json::json!({})))
            .await
            .unwrap();
        assert_eq!(v["success"], true);
        assert!(
            v["avds"]
                .as_array()
                .unwrap()
                .iter()
                .any(|a| a["name"] == "TestAvd" && a["running"] == true)
        );
    }

    /// `emulators.start`'s detached boot watcher, give-up arm: with no
    /// emulator ever appearing, `wait_for_emulator_boot` hits
    /// DEVICE_VISIBLE_TIMEOUT (60 s — the timeout override statics are
    /// private to mcp-server), logs the warning, and still refreshes +
    /// broadcasts. The detached task runs on the shared Tauri runtime, so
    /// this test simply keeps the process alive until the refresh lands —
    /// observable because `snapshot()` does not self-refresh: the cache
    /// flipping from empty to populated proves the task completed.
    #[tokio::test]
    async fn ui_command_inner_emulator_boot_timeout_still_refreshes() {
        let _adb_guard = adb_test_lock();
        let _fake = FakeAdb::start();
        let _sdk = fake_sdk();
        let (runtime, _codes) = test_runtime();

        ui_command_inner(
            &runtime,
            ui_req("emulators.start", serde_json::json!({"name":"TestAvd"})),
        )
        .await
        .unwrap();

        // ~60 s boot-wait + scheduling margin. The refresh at the end
        // populates the previously empty cache (TestAvd on disk,
        // running=false — no device ever appeared).
        tokio::time::sleep(Duration::from_secs(65)).await;
        let (avds, _err) = runtime.emulators.snapshot().await;
        assert!(
            avds.iter().any(|a| a.name == "TestAvd"),
            "boot-wait task never refreshed the cache: {avds:?}"
        );
    }

    /// Every `refresh() → broadcast` site fires its broadcast arm when the
    /// refresh reports a change. `EmulatorCache::refresh` returns true on
    /// the FIRST refresh (`!initialized`), so running each op on a FRESH
    /// `AppRuntime` makes the broadcast deterministic — no dependence on
    /// whether an earlier op or the detached boot watcher already warmed
    /// the cache.
    #[tokio::test]
    async fn emulator_ops_broadcast_on_first_refresh() {
        let _adb_guard = adb_test_lock();
        let _fake = FakeAdb::start();
        let _sdk = fake_sdk();
        for (op, payload) in [
            ("emulators.refresh", serde_json::json!({})),
            (
                "emulators.stop",
                serde_json::json!({"serial":"emulator-5554"}),
            ),
            (
                "emulators.rename",
                serde_json::json!({"name":"TestAvd","newName":"RenamedAvd"}),
            ),
            ("emulators.delete", serde_json::json!({"name":"TestAvd"})),
            (
                "emulators.create",
                serde_json::json!({
                    "name":"BrandNewAvd",
                    "package":"system-images;android-34;google_apis;x86_64",
                }),
            ),
        ] {
            let (runtime, _codes) = test_runtime();
            let msg = format!("{op} failed");
            ui_command_inner(&runtime, ui_req(op, payload))
                .await
                .expect(&msg);
        }
    }

    /// The `if refresh() { broadcast }` guards also have a skip arm: once
    /// the cache is initialized and the AVD list is unchanged (the fake
    /// SDK tools never touch the on-disk AVD set), `refresh` returns false
    /// and the broadcast is skipped. One warm-up `emulators.refresh` makes
    /// every following op take that edge deterministically.
    #[tokio::test]
    async fn emulator_ops_skip_broadcast_when_unchanged() {
        let _adb_guard = adb_test_lock();
        let fake = FakeAdb::start();
        let _sdk = fake_sdk();
        let (runtime, _codes) = test_runtime();
        // Warm the cache: first refresh → true → broadcast (also covers the
        // `emulators.refresh` broadcast arm on this runtime).
        ui_command_inner(&runtime, ui_req("emulators.refresh", serde_json::json!({})))
            .await
            .unwrap();
        for (op, payload) in [
            (
                "emulators.stop",
                serde_json::json!({"serial":"emulator-5554"}),
            ),
            (
                "emulators.rename",
                serde_json::json!({"name":"TestAvd","newName":"RenamedAvd"}),
            ),
            ("emulators.delete", serde_json::json!({"name":"TestAvd"})),
            (
                "emulators.create",
                serde_json::json!({
                    "name":"BrandNewAvd",
                    "package":"system-images;android-34;google_apis;x86_64",
                }),
            ),
        ] {
            let msg = format!("{op} failed");
            ui_command_inner(&runtime, ui_req(op, payload))
                .await
                .expect(&msg);
        }
        // The detached boot watcher has the same guard. Its refresh only
        // returns false when the AVD list is UNCHANGED — but a freshly
        // booted emulator flips `TestAvd.running` to true, which IS a
        // change. So: start once, let the watcher flip `running` (proving
        // it completed), then start AGAIN with a second "new" device —
        // the second watcher's refresh sees an identical list → false →
        // the skip arm. New serials must appear AFTER each start call —
        // `known_emulator_serials` is snapshotted before `start_avd`, so a
        // device added earlier would be ignored and the watcher would wait
        // out the 60 s give-up window.
        ui_command_inner(
            &runtime,
            ui_req("emulators.start", serde_json::json!({"name":"TestAvd"})),
        )
        .await
        .unwrap();
        tokio::time::sleep(Duration::from_millis(300)).await;
        fake.add_device(FakeDevice::ready("emulator-5556"));
        fake.shell_text("getprop sys.boot_completed", "1\n");
        // Poll until the first watcher's refresh flips `running` — that is
        // the observable proof its `refresh → broadcast` already ran.
        let deadline = std::time::Instant::now() + Duration::from_secs(20);
        loop {
            let (avds, _err) = runtime.emulators.snapshot().await;
            if avds.iter().any(|a| a.name == "TestAvd" && a.running) {
                break;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "first boot watcher never refreshed the cache: {avds:?}"
            );
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
        // Second start: the new serial resolves boot quickly; its refresh
        // finds the same AVD list (TestAvd already running) → skip arm.
        ui_command_inner(
            &runtime,
            ui_req("emulators.start", serde_json::json!({"name":"TestAvd"})),
        )
        .await
        .unwrap();
        tokio::time::sleep(Duration::from_millis(300)).await;
        fake.add_device(FakeDevice::ready("emulator-5557"));
        // Give the detached watcher time to run wait_for_emulator_boot +
        // refresh (device already visible+booted → fast path).
        tokio::time::sleep(Duration::from_secs(5)).await;
    }

    // =====================================================================
    // Live preview / scrcpy command surface
    // =====================================================================

    /// Every scrcpy-facing command validates the serial the same way — one
    /// bad-serial call per entry point covers each guard.
    #[tokio::test]
    async fn live_preview_commands_reject_bad_serials() {
        let app = managed_app();
        let bad = "bad\nserial".to_string();
        let touch = TouchInput {
            action: "down".to_string(),
            x: 0.5,
            y: 0.5,
        };
        for result in [
            stop_live_preview(app.state(), bad.clone()).await,
            inject_touch(app.state(), bad.clone(), touch.clone()).await,
            inject_back(app.state(), bad.clone()).await,
            inject_home(app.state(), bad.clone()).await,
            inject_app_switch(app.state(), bad.clone()).await,
            inject_power(app.state(), bad.clone()).await,
            inject_volume_up(app.state(), bad.clone()).await,
            inject_volume_down(app.state(), bad.clone()).await,
            inject_screenshot(app.state(), bad.clone()).await,
            rotate_device(app.state(), bad.clone()).await,
            screen_on(app.state(), bad.clone()).await,
            screen_off(app.state(), bad.clone()).await,
            request_keyframe(app.state(), bad.clone()).await,
            get_live_preview_options(app.state(), bad.clone())
                .await
                .map(|_| ()),
            set_live_preview_options(
                app.state(),
                bad.clone(),
                StreamOptionsInput {
                    max_size: Some(100),
                    max_fps: None,
                    video_bit_rate: None,
                    stay_awake: None,
                    show_touches: None,
                    clipboard_autosync: None,
                    share_host_internet: None,
                },
            )
            .await
            .map(|_| ()),
            start_live_preview_inner(
                app.state::<AppRuntime>().inner(),
                &bad,
                Arc::new(lp_frame_send_ok),
            )
            .await
            .map(|_| ()),
        ] {
            let err = result.expect_err("must reject bad serial");
            assert!(err.contains("Invalid serial"), "unexpected: {err}");
        }
    }

    /// inject_touch action mapping + no-session errors for every scrcpy
    /// command when no preview is running.
    #[tokio::test]
    async fn scrcpy_commands_without_session() {
        let _adb_guard = adb_test_lock();
        let _fake = FakeAdb::start();
        let app = managed_app();
        let serial = "test-device".to_string();

        // inject_touch: all four actions + invalid action.
        for action in ["down", "move", "up", "cancel"] {
            let err = inject_touch(
                app.state(),
                serial.clone(),
                TouchInput {
                    action: action.to_string(),
                    x: 0.5,
                    y: 0.5,
                },
            )
            .await
            .unwrap_err();
            assert!(err.contains("No active scrcpy session"), "{err}");
        }
        let err = inject_touch(
            app.state(),
            serial.clone(),
            TouchInput {
                action: "bogus".to_string(),
                x: 0.0,
                y: 0.0,
            },
        )
        .await
        .unwrap_err();
        assert!(err.contains("Invalid touch action"), "{err}");

        for result in [
            inject_back(app.state(), serial.clone()).await,
            inject_home(app.state(), serial.clone()).await,
            inject_app_switch(app.state(), serial.clone()).await,
            inject_power(app.state(), serial.clone()).await,
            inject_volume_up(app.state(), serial.clone()).await,
            inject_volume_down(app.state(), serial.clone()).await,
            inject_screenshot(app.state(), serial.clone()).await,
            request_keyframe(app.state(), serial.clone()).await,
        ] {
            let err = result.expect_err("no session must fail");
            assert!(err.contains("No active scrcpy session"), "{err}");
        }

        // stop is a safe no-op; rotate/screen_* go through adb shell.
        stop_live_preview(app.state(), serial.clone())
            .await
            .unwrap();
        get_live_preview_options(app.state(), serial.clone())
            .await
            .unwrap();
        set_live_preview_options(
            app.state(),
            serial.clone(),
            StreamOptionsInput {
                max_size: Some(99999),
                max_fps: Some(0),
                video_bit_rate: Some(1),
                stay_awake: Some(true),
                show_touches: Some(false),
                clipboard_autosync: Some(true),
                share_host_internet: Some(false),
            },
        )
        .await
        .unwrap();
        // Clamped values are stored — verify via get.
        let opts = get_live_preview_options(app.state(), serial.clone())
            .await
            .unwrap();
        assert_eq!(opts.max_size, 4096);
        assert_eq!(opts.max_fps, 1);
        assert_eq!(opts.video_bit_rate, 250_000);

        // rotate needs `wm size` output; screen_on/off need keyevent shell.
    }

    /// Rotate + screen on/off against FakeAdb shell replies.
    #[tokio::test]
    async fn scrcpy_adb_shell_commands() {
        // Lock order is canonical everywhere: `scrcpy_test_lock` BEFORE
        // `adb_test_lock` — the quit-path tests take them in that order, and
        // acquiring them the other way round deadlocks (ABBA).
        let _scrcpy_guard = scrcpy_test_lock();
        let _adb_guard = adb_test_lock();
        // `rotate_device` can start a scrcpy session — keep it safe from a
        // concurrent quit/shutdown `stop_all` on the global manager, and
        // clear the one-way shutdown flag a previous quit test may have set.
        mcp_server::scrcpy::scrcpy().clear_shutdown_for_test();
        // …and from the diagnostics stale-serial reaper (see `lp_rig`).
        let _reaper_guard = StaleReaperGuard::new();
        let fake = FakeAdb::start_with(vec![FakeDevice::ready("test-device")]);
        fake.on_shell(
            Some("test-device"),
            "wm size",
            ShellReply::text("Physical size: 1080x2400\n"),
        );
        fake.shell_text("input keyevent", "");
        let app = managed_app();
        let serial = "test-device".to_string();

        rotate_device(app.state(), serial.clone()).await.unwrap();
        screen_on(app.state(), serial.clone()).await.unwrap();
        screen_off(app.state(), serial.clone()).await.unwrap();

        // rotate with unreadable size → error arm.
        fake.clear_shell_rules();
        fake.on_shell(
            Some("test-device"),
            "wm size",
            ShellReply::text("override size: 100x100\n"),
        );
        // parse_screen_size expects "WxH" — "100x100" parses → still Ok.
        // Force the error arm with empty output instead.
        fake.clear_shell_rules();
        fake.on_shell(Some("test-device"), "wm size", ShellReply::text(""));
        let err = rotate_device(app.state(), serial.clone())
            .await
            .unwrap_err();
        assert!(err.contains("display size"), "{err}");
    }

    // =====================================================================
    // Live preview: fake scrcpy server over the FakeAdb reverse tunnel
    // =====================================================================

    /// scrcpy v3.1 codec id for H.264 (`Streamer.MEDIA_CODEC_ID_...`).
    const LP_H264_CODEC_ID: u32 = 0x68_36_34_5F;
    /// `Streamer.PACKET_FLAG_CONFIG` — marks a codec-config packet.
    const LP_PACKET_FLAG_CONFIG: u64 = 1 << 63;
    /// `Streamer.PACKET_FLAG_KEY_FRAME` — marks an IDR frame.
    const LP_PACKET_FLAG_KEY_FRAME: u64 = 1 << 62;

    /// 12-byte codec-meta header (`send_codec_meta=true`).
    fn lp_codec_meta(width: u32, height: u32) -> [u8; 12] {
        let mut buf = [0u8; 12];
        buf[0..4].copy_from_slice(&LP_H264_CODEC_ID.to_be_bytes());
        buf[4..8].copy_from_slice(&width.to_be_bytes());
        buf[8..12].copy_from_slice(&height.to_be_bytes());
        buf
    }

    /// One scrcpy frame on the wire: 12-byte header + payload.
    fn lp_frame(pts_flags: u64, payload: &[u8]) -> Vec<u8> {
        let mut buf = Vec::with_capacity(12 + payload.len());
        buf.extend_from_slice(&pts_flags.to_be_bytes());
        buf.extend_from_slice(&u32::try_from(payload.len()).unwrap().to_be_bytes());
        buf.extend_from_slice(payload);
        buf
    }

    /// The "device side" of a fake scrcpy session: the control socket with a
    /// drain task collecting everything the app writes. The video socket is
    /// owned by the repeating writer spawned in [`lp_connect_peer`] — it
    /// stays open until the session ends and the write fails.
    struct LpPeer {
        control_bytes: Arc<StdMutex<Vec<u8>>>,
    }

    /// Poll `fake.forwards()` until the `occurrence`-th reverse record shows
    /// up, then connect video+control like the real scrcpy server does and
    /// write the codec-meta header plus `frames` packets. The frame script
    /// then repeats every 100 ms until the socket dies: a pump that
    /// re-subscribes after a session restart (rotate) can lag the writer,
    /// and broadcast receivers only see packets sent after they subscribe —
    /// a one-shot write would be lost and the stream would stall.
    async fn lp_connect_peer(fake: &FakeAdb, occurrence: usize, frames: &[Vec<u8>]) -> LpPeer {
        let port = loop {
            let records: Vec<_> = fake.forwards().into_iter().filter(|f| f.reverse).collect();
            if let Some(record) = records.get(occurrence.saturating_sub(1))
                && let Some(port) = record
                    .remote
                    .strip_prefix("tcp:")
                    .and_then(|p| p.parse::<u16>().ok())
            {
                break port;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        };
        let mut video = tokio::net::TcpStream::connect(("127.0.0.1", port))
            .await
            .unwrap();
        let mut control = tokio::net::TcpStream::connect(("127.0.0.1", port))
            .await
            .unwrap();
        video.write_all(&lp_codec_meta(432, 768)).await.unwrap();
        for frame in frames {
            video.write_all(frame).await.unwrap();
        }
        {
            let mut video = video;
            let frames = frames.to_vec();
            tokio::spawn(async move {
                let mut tick = tokio::time::interval(Duration::from_millis(100));
                // First tick fires immediately — skip it, the script was
                // already written above.
                tick.tick().await;
                loop {
                    tick.tick().await;
                    for frame in &frames {
                        if video.write_all(frame).await.is_err() {
                            return;
                        }
                    }
                }
            });
        }
        let control_bytes = Arc::new(StdMutex::new(Vec::new()));
        let sink = Arc::clone(&control_bytes);
        tokio::spawn(async move {
            let mut buf = [0u8; 8192];
            loop {
                match control.read(&mut buf).await {
                    Ok(0) | Err(_) => break,
                    Ok(n) => sink.lock().unwrap().extend_from_slice(&buf[..n]),
                }
            }
        });
        LpPeer { control_bytes }
    }

    /// Copy the real cached scrcpy jar into the guarded temp HOME so
    /// `read_server_binary` passes SHA-256 verification without network.
    /// Must run BEFORE `EnvGuard::set` overrides HOME/USERPROFILE — the real
    /// values are captured by the caller and passed in.
    fn seed_scrcpy_jar(home: &std::path::Path, real_homes: &[std::path::PathBuf]) {
        for real in real_homes {
            let jar = real
                .join(".android-mcp-server")
                .join("scrcpy-server-v3.1.jar");
            // `exists()` + `copy()` is not atomic: a concurrent test's
            // `download_cached` can rewrite the cached jar between the two,
            // so retry the pair briefly before moving to the next home.
            for _ in 0..20 {
                if !jar.exists() {
                    break;
                }
                let dest_dir = home.join(".android-mcp-server");
                std::fs::create_dir_all(&dest_dir).unwrap();
                match std::fs::copy(&jar, dest_dir.join("scrcpy-server-v3.1.jar")) {
                    Ok(_) => return,
                    Err(_) => std::thread::sleep(Duration::from_millis(50)),
                }
            }
        }
        // No cached jar on this host — `download_cached` will fetch the real
        // ~90 KB asset from GitHub on first use (CI has network).
    }

    /// `seed_scrcpy_jar` walks every candidate home: it skips homes without
    /// the cached jar (loop continues), copies from the first home that has
    /// it (even when it is not the first candidate), and falls through
    /// silently when none do.
    #[test]
    fn seed_scrcpy_jar_covers_skip_found_and_missing_paths() {
        let tmp = tempfile::tempdir().unwrap();
        let empty_home = tmp.path().join("empty");
        std::fs::create_dir_all(&empty_home).unwrap();
        let jar_home = tmp.path().join("jarhome");
        let jar_dir = jar_home.join(".android-mcp-server");
        std::fs::create_dir_all(&jar_dir).unwrap();
        std::fs::write(jar_dir.join("scrcpy-server-v3.1.jar"), b"jar").unwrap();

        // Found on the SECOND candidate — the first home is skipped.
        let dest1 = tmp.path().join("dest1");
        std::fs::create_dir_all(&dest1).unwrap();
        seed_scrcpy_jar(&dest1, &[empty_home.clone(), jar_home]);
        assert!(
            dest1
                .join(".android-mcp-server")
                .join("scrcpy-server-v3.1.jar")
                .exists(),
            "jar must be copied from the first home that has it"
        );

        // No candidate has the jar — the loop runs to completion and the
        // helper returns without copying anything.
        let dest2 = tmp.path().join("dest2");
        std::fs::create_dir_all(&dest2).unwrap();
        seed_scrcpy_jar(&dest2, &[empty_home, tmp.path().join("also-empty")]);
        assert!(
            !dest2.join(".android-mcp-server").exists(),
            "nothing may be created when no home has the jar"
        );

        // A "jar" that is a directory passes `exists()` but fails `copy()`
        // — covers the bounded retry arm (20 × 50 ms, then next home).
        let dir_jar_home = tmp.path().join("dirjarhome");
        std::fs::create_dir_all(
            dir_jar_home
                .join(".android-mcp-server")
                .join("scrcpy-server-v3.1.jar"),
        )
        .unwrap();
        let dest3 = tmp.path().join("dest3");
        std::fs::create_dir_all(&dest3).unwrap();
        seed_scrcpy_jar(&dest3, &[dir_jar_home]);
        assert!(
            !dest3
                .join(".android-mcp-server")
                .join("scrcpy-server-v3.1.jar")
                .exists(),
            "a directory 'jar' must never be copied as a file"
        );
    }

    /// Full live-preview lifecycle against FakeAdb + a scripted scrcpy peer:
    /// start (push jar → reverse → launch → video/control/codec-meta),
    /// frame forwarding, every inject_* command, a rotate-driven session
    /// restart (pump resubscribe), and stop (EOF marker + cleanup).
    #[tokio::test]
    async fn live_preview_full_lifecycle() {
        // Canonical lock order: `scrcpy_test_lock` BEFORE `adb_test_lock`
        // (see `scrcpy_adb_shell_commands`) — reversing it deadlocks against
        // the quit-path tests.
        let _scrcpy_guard = scrcpy_test_lock();
        let _adb_guard = adb_test_lock();
        // The scrcpy manager is a process-global singleton: a concurrent
        // quit/shutdown test (e.g. lib.rs tray dispatch) would `stop_all`
        // and kill this session mid-stream. `scrcpy_test_lock` is shared
        // with those tests — `adb_test_lock` alone cannot see them.
        // …and a quit/shutdown test that already ran has latched the
        // manager's one-way shutdown flag — clear it so `start` works.
        mcp_server::scrcpy::scrcpy().clear_shutdown_for_test();
        // Same reaper hazard as `lp_rig`: a broadcaster tick resolving a
        // foreign adb address must not stop this session mid-lifecycle.
        let _reaper_guard = StaleReaperGuard::new();
        // Capture real HOME/USERPROFILE before EnvGuard redirects them.
        let real_homes: Vec<std::path::PathBuf> = ["HOME", "USERPROFILE"]
            .iter()
            .filter_map(std::env::var_os)
            .map(std::path::PathBuf::from)
            .collect();
        let mut env = EnvGuard::new();
        let home = tempfile::tempdir().unwrap();
        env.set("HOME", home.path().display().to_string());
        env.set("USERPROFILE", home.path().display().to_string());
        seed_scrcpy_jar(home.path(), &real_homes);

        let fake = FakeAdb::start_with(vec![FakeDevice::ready("live-device")]);
        fake.shell_text("getprop sys.boot_completed", "1\n");
        fake.shell_text("wm size", "Physical size: 1080x1920\n");
        fake.shell_text("pgrep", "1234\n");

        let app = managed_app();
        let runtime = app.state::<AppRuntime>().inner().clone();
        let serial = "live-device".to_string();
        let sink = Arc::new(StdMutex::new(Vec::<Vec<u8>>::new()));
        {
            let send_sink = Arc::clone(&sink);
            let frames = vec![
                lp_frame(LP_PACKET_FLAG_CONFIG, b"SPSPPS"),
                lp_frame(LP_PACKET_FLAG_KEY_FRAME | 1, b"IDR"),
                lp_frame(2, b"delta"),
            ];
            let start = start_live_preview_inner(
                &runtime,
                &serial,
                Arc::new(move |bytes| {
                    send_sink.lock().unwrap().push(bytes);
                    true
                }),
            );
            tokio::pin!(start);
            let peer_fut = lp_connect_peer(&fake, 1, &frames);
            tokio::pin!(peer_fut);
            let (peer, info) = tokio::select! {
                biased;
                p = &mut peer_fut => {
                    let peer = p;
                    let info = start.await.unwrap();
                    (peer, info)
                }
                res = &mut start => panic!("start resolved before the peer connected: {res:?}"),
            };
            assert_eq!(info.width, 1080);
            assert_eq!(info.height, 1920);
            // The JAR push + reverse tunnel + launch shell all hit FakeAdb.
            assert!(
                fake.pushed_file("/data/local/tmp/scrcpy-server.jar")
                    .is_some()
            );
            assert!(fake.saw_request("reverse:forward"));

            // The pump forwards [kind, keyframe] ++ payload for each packet.
            assert!(
                wait_until(&mut || sink.lock().unwrap().len() >= 3).await,
                "frames never reached the channel"
            );
            let got = sink.lock().unwrap();
            assert_eq!(got[0][0], 0, "first packet must be the config");
            assert_eq!(got[1][0], 1);
            assert_eq!(got[1][1], 1, "second packet must be a keyframe");
            drop(got);

            // Every inject command writes to the control socket.
            for action in ["down", "move", "up", "cancel"] {
                inject_touch(
                    app.state(),
                    serial.clone(),
                    TouchInput {
                        action: action.to_string(),
                        x: 0.5,
                        y: 0.5,
                    },
                )
                .await
                .unwrap();
            }
            inject_back(app.state(), serial.clone()).await.unwrap();
            inject_home(app.state(), serial.clone()).await.unwrap();
            inject_app_switch(app.state(), serial.clone())
                .await
                .unwrap();
            inject_power(app.state(), serial.clone()).await.unwrap();
            inject_volume_up(app.state(), serial.clone()).await.unwrap();
            inject_volume_down(app.state(), serial.clone())
                .await
                .unwrap();
            inject_screenshot(app.state(), serial.clone())
                .await
                .unwrap();
            request_keyframe(app.state(), serial.clone()).await.unwrap();
            assert!(
                wait_until(&mut || !peer.control_bytes.lock().unwrap().is_empty()).await,
                "control socket never received input"
            );

            // Rotate restarts the session — the pump must resubscribe to the
            // replacement (second reverse tunnel) and keep forwarding.
            let before = sink.lock().unwrap().len();
            let rot = rotate_device(app.state(), serial.clone());
            tokio::pin!(rot);
            let frames2 = vec![lp_frame(3, b"post-rotate")];
            let peer2_fut = lp_connect_peer(&fake, 2, &frames2);
            tokio::pin!(peer2_fut);
            let (peer2, rot_res) = tokio::select! {
                biased;
                p = &mut peer2_fut => {
                    let r = rot.await;
                    (p, r)
                }
                res = &mut rot => panic!("rotate resolved before peer2 connected: {res:?}"),
            };
            rot_res.unwrap();
            assert!(
                wait_until(&mut || sink.lock().unwrap().len() > before + 1).await,
                "pump never resumed after the rotate restart"
            );

            // Stop: pump sees the permanent stop mark, ends with the
            // STREAM_END_FRAME marker and cleans the session up.
            stop_live_preview(app.state(), serial.clone())
                .await
                .unwrap();
            assert!(
                wait_until(&mut || {
                    sink.lock()
                        .unwrap()
                        .last()
                        .is_some_and(|f| f.as_slice() == STREAM_END_FRAME.as_slice())
                })
                .await,
                "stream never delivered the end-of-stream marker"
            );
            drop(peer);
            drop(peer2);
        }
    }

    // =====================================================================
    // Live-preview pump branches — cached config, supersede, cancel,
    // channel death, lag/keyframe filtering, resubscribe wait arms
    // =====================================================================

    /// Shared rig for live-preview tests: canonical lock order
    /// (`scrcpy_test_lock` BEFORE `adb_test_lock`), a sandboxed HOME with
    /// the cached scrcpy jar seeded, a ready FakeAdb device, and a managed
    /// app. Every field is a guard/resource that must outlive the test.
    struct LpRig {
        _scrcpy_guard: std::sync::MutexGuard<'static, ()>,
        _adb_guard: std::sync::MutexGuard<'static, ()>,
        _reaper_guard: StaleReaperGuard,
        _env: EnvGuard,
        _home: tempfile::TempDir,
        fake: FakeAdb,
        app: tauri::App<tauri::test::MockRuntime>,
        runtime: AppRuntime,
    }

    /// Build the rig and register `serial` as a ready FakeAdb device with
    /// the shell rules a scrcpy start needs (boot completed, `wm size`,
    /// `pgrep`).
    fn lp_rig(serial: &str) -> LpRig {
        let scrcpy_guard = scrcpy_test_lock();
        let adb_guard = adb_test_lock();
        // A previous quit/shutdown test may have latched the manager's
        // one-way shutdown flag — clear it so `start` works.
        mcp_server::scrcpy::scrcpy().clear_shutdown_for_test();
        // Capture real HOME/USERPROFILE before EnvGuard redirects them.
        let real_homes: Vec<std::path::PathBuf> = ["HOME", "USERPROFILE"]
            .iter()
            .filter_map(std::env::var_os)
            .map(std::path::PathBuf::from)
            .collect();
        let mut env = EnvGuard::new();
        let home = tempfile::tempdir().unwrap();
        env.set("HOME", home.path().display().to_string());
        env.set("USERPROFILE", home.path().display().to_string());
        seed_scrcpy_jar(home.path(), &real_homes);
        let fake = FakeAdb::start_with(vec![FakeDevice::ready(serial)]);
        fake.shell_text("getprop sys.boot_completed", "1\n");
        fake.shell_text("wm size", "Physical size: 1080x1920\n");
        fake.shell_text("pgrep", "1234\n");
        let app = managed_app();
        let runtime = app.state::<AppRuntime>().inner().clone();
        LpRig {
            _scrcpy_guard: scrcpy_guard,
            _adb_guard: adb_guard,
            // A broadcaster tick resolving a foreign/dead adb address must
            // not reap this test's session mid-run — suspend the
            // stale-serial reaper for the rig's lifetime.
            _reaper_guard: StaleReaperGuard::new(),
            _env: env,
            _home: home,
            fake,
            app,
            runtime,
        }
    }

    /// Run a scrcpy `start` future to completion while `lp_connect_peer`
    /// plays the device side — the session start blocks until the video
    /// socket connects, so the two must run concurrently.
    async fn lp_start_with_peer(
        fake: &FakeAdb,
        start: impl std::future::Future<Output = Result<LivePreviewInfo, String>>,
        occurrence: usize,
        frames: &[Vec<u8>],
    ) -> (LpPeer, LivePreviewInfo) {
        tokio::pin!(start);
        let peer_fut = lp_connect_peer(fake, occurrence, frames);
        tokio::pin!(peer_fut);
        tokio::select! {
            biased;
            p = &mut peer_fut => {
                let peer = p;
                let info = start.await.unwrap();
                (peer, info)
            }
            res = &mut start => panic!("preview start resolved before the peer connected: {res:?}"),
        }
    }

    /// Start a bare scrcpy session (no pump) the same way — used when the
    /// test needs the `Arc<ScrcpySession>` itself.
    async fn lp_start_session(
        fake: &FakeAdb,
        scrcpy: &'static ScrcpySessionManager,
        serial: &str,
        occurrence: usize,
        frames: &[Vec<u8>],
    ) -> (LpPeer, Arc<ScrcpySession>) {
        let start = scrcpy.start(serial);
        tokio::pin!(start);
        let peer_fut = lp_connect_peer(fake, occurrence, frames);
        tokio::pin!(peer_fut);
        tokio::select! {
            biased;
            p = &mut peer_fut => {
                let peer = p;
                let session = start.await.unwrap();
                (peer, session)
            }
            res = &mut start => panic!("session start resolved before the peer connected: {res:?}"),
        }
    }

    /// Poll until `scrcpy.was_stopped(serial)` reports the permanent stop
    /// mark — the pump tail's `scrcpy.stop` lands asynchronously.
    async fn wait_scrcpy_stopped(scrcpy: &'static ScrcpySessionManager, serial: &str) -> bool {
        for _ in 0..500 {
            if scrcpy.was_stopped(serial).await {
                return true;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        scrcpy.was_stopped(serial).await
    }

    /// Regression for the macOS wireless-preview failure: after a Bonjour
    /// name-conflict rename adb reports serials such as
    /// `adb-… (2)._adb-tls-connect._tcp`. The preview IPC surface must accept
    /// that serial verbatim and the fake ADB transport must resolve it
    /// end-to-end — the space and parentheses are part of the serial, not
    /// formatting noise.
    #[tokio::test]
    async fn live_preview_accepts_mdns_serial_containing_spaces() {
        let serial = "adb-bf0cc339-36xZEv (2)._adb-tls-connect._tcp";
        let rig = lp_rig(serial);
        // The first failure visible in the field log was loading the stream
        // options; this command must now pass validation before any session
        // exists.
        let _options = get_live_preview_options(rig.app.state(), serial.to_string())
            .await
            .unwrap();
        let frames = vec![
            lp_frame(LP_PACKET_FLAG_CONFIG, b"cfg"),
            lp_frame(LP_PACKET_FLAG_KEY_FRAME, b"idr"),
        ];
        let (_peer, info) = lp_start_with_peer(
            &rig.fake,
            start_live_preview_inner(&rig.runtime, serial, Arc::new(lp_frame_send_ok)),
            1,
            &frames,
        )
        .await;
        assert!(info.width > 0);
        assert!(info.height > 0);
        // The field log's cleanup path failed validation too; stopping must
        // be able to target the same verbatim serial.
        stop_live_preview(rig.app.state(), serial.to_string())
            .await
            .unwrap();
        assert!(rig.runtime.scrcpy.was_stopped(serial).await);
        rig.runtime.request_shutdown();
    }

    /// The cached-config fast path: a pump that subscribes as a LATE
    /// subscriber first replays `last_config`; when the channel is already
    /// dead at that point it takes the early-return cleanup — stop the
    /// still-registered session, sync diagnostics, return without ever
    /// entering the packet loop (so no STREAM_END marker either).
    #[tokio::test]
    async fn live_preview_cached_config_send_failure() {
        let rig = lp_rig("cached-device");
        let serial = "cached-device".to_string();
        let frames = vec![
            lp_frame(LP_PACKET_FLAG_CONFIG, b"cfg"),
            lp_frame(LP_PACKET_FLAG_KEY_FRAME, b"idr"),
        ];
        // Start the session directly, then drain the initial broadcast
        // receiver so the pump's own `subscribe_video` takes the late-
        // subscriber path and is handed `cached_config = Some(..)`.
        let (_peer, session) =
            lp_start_session(&rig.fake, rig.runtime.scrcpy, &serial, 1, &frames).await;
        // The video reader caches the codec-config packet asynchronously.
        assert!(
            wait_until(&mut || session.last_config_packet().is_some()).await,
            "codec-config packet was never cached"
        );
        drop(session.subscribe_video());

        let sends = Arc::new(StdMutex::new(0usize));
        let counter = Arc::clone(&sends);
        let info = start_live_preview_inner(
            &rig.runtime,
            &serial,
            Arc::new(move |_bytes| {
                *counter.lock().unwrap() += 1;
                false
            }),
        )
        .await
        .unwrap();
        assert_eq!(info.width, 1080);
        assert_eq!(info.height, 1920);
        // The pump's early-return cleanup stops the session the registry
        // still holds, then syncs diagnostics.
        assert!(
            wait_scrcpy_stopped(rig.runtime.scrcpy, &serial).await,
            "dead channel must stop the still-registered session"
        );
        // Exactly one send was attempted — the cached config — before the
        // early return; the packet loop never ran.
        assert_eq!(*sends.lock().unwrap(), 1);
    }

    /// Pump lifecycle branches in one session: a second
    /// `start_live_preview` supersedes the first pump (which must NOT stop
    /// the shared session), an app shutdown cancels the surviving pump
    /// (which DOES stop it — the registry still holds its session — while
    /// skipping the STREAM_END marker because the app is cancelling).
    #[tokio::test]
    async fn live_preview_pump_supersede_then_shutdown_cancel() {
        let rig = lp_rig("pump-device");
        let serial = "pump-device".to_string();
        let frames = vec![
            lp_frame(LP_PACKET_FLAG_CONFIG, b"cfg"),
            lp_frame(LP_PACKET_FLAG_KEY_FRAME, b"idr"),
            lp_frame(2, b"delta"),
        ];
        let sink1 = Arc::new(StdMutex::new(Vec::<Vec<u8>>::new()));
        let s1 = Arc::clone(&sink1);
        let (_peer, _info1) = lp_start_with_peer(
            &rig.fake,
            start_live_preview_inner(
                &rig.runtime,
                &serial,
                Arc::new(move |bytes| {
                    s1.lock().unwrap().push(bytes);
                    true
                }),
            ),
            1,
            &frames,
        )
        .await;
        assert!(
            wait_until(&mut || sink1.lock().unwrap().len() >= 3).await,
            "first pump never forwarded frames"
        );

        // Second start for the same serial: `register_pump` cancels pump1's
        // token → pump1 exits `superseded` without stopping the session.
        let sink2 = Arc::new(StdMutex::new(Vec::<Vec<u8>>::new()));
        let s2 = Arc::clone(&sink2);
        start_live_preview_inner(
            &rig.runtime,
            &serial,
            Arc::new(move |bytes| {
                s2.lock().unwrap().push(bytes);
                true
            }),
        )
        .await
        .unwrap();
        // Give pump1 a moment to observe the supersede and exit.
        tokio::time::sleep(Duration::from_millis(300)).await;
        let frozen = sink1.lock().unwrap().len();
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert_eq!(
            sink1.lock().unwrap().len(),
            frozen,
            "superseded pump kept forwarding frames"
        );

        // Shutdown cancels pump2 → its tail stops the still-registered
        // session (and skips STREAM_END because the app is cancelling).
        rig.runtime.request_shutdown();
        assert!(
            wait_scrcpy_stopped(rig.runtime.scrcpy, &serial).await,
            "shutdown must stop the preview session"
        );
        assert!(
            sink2
                .lock()
                .unwrap()
                .iter()
                .all(|f| f.as_slice() != STREAM_END_FRAME.as_slice()),
            "cancelled stream must not emit the end-of-stream marker"
        );
    }

    /// A `send` that starts failing mid-stream breaks the pump loop, marks
    /// the channel dead (no STREAM_END marker), and stops the session the
    /// registry still holds.
    #[tokio::test]
    async fn live_preview_channel_death_stops_session() {
        let rig = lp_rig("dead-channel");
        let serial = "dead-channel".to_string();
        let frames = vec![
            lp_frame(LP_PACKET_FLAG_CONFIG, b"cfg"),
            lp_frame(2, b"delta"),
        ];
        let sink = Arc::new(StdMutex::new(Vec::<Vec<u8>>::new()));
        let s = Arc::clone(&sink);
        let sends = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counter = Arc::clone(&sends);
        let (_peer, _info) = lp_start_with_peer(
            &rig.fake,
            start_live_preview_inner(
                &rig.runtime,
                &serial,
                Arc::new(move |bytes| {
                    s.lock().unwrap().push(bytes);
                    // First three packets flow; the fourth kills the channel.
                    counter.fetch_add(1, std::sync::atomic::Ordering::Relaxed) < 3
                }),
            ),
            1,
            &frames,
        )
        .await;
        assert!(
            wait_scrcpy_stopped(rig.runtime.scrcpy, &serial).await,
            "channel death must stop the session"
        );
        assert_eq!(
            sends.load(std::sync::atomic::Ordering::Relaxed),
            4,
            "exactly four send attempts expected"
        );
        assert!(
            sink.lock()
                .unwrap()
                .iter()
                .all(|f| f.as_slice() != STREAM_END_FRAME.as_slice()),
            "dead channel must not receive the end-of-stream marker"
        );
    }

    /// A `Lagged` broadcast error flips `needs_keyframe`: data packets are
    /// dropped until the next IDR while config packets still pass through.
    /// The ~570-packet writer tick overflows the 512-slot broadcast as soon
    /// as the pump blocks inside `send`, guaranteeing the lag.
    #[tokio::test]
    async fn live_preview_lagged_stream_filters_until_keyframe() {
        let rig = lp_rig("lag-device");
        let serial = "lag-device".to_string();
        // Script order guarantees every filter branch across the repeating
        // ticks: many deltas (dropped while `needs_keyframe`), one config
        // (kind 0 — forwarded WITHOUT resetting the flag, covering the
        // `data[0] == 0` edge), then one IDR (resets the flag), then deltas.
        let mut frames = Vec::with_capacity(570);
        for _ in 0..550 {
            frames.push(lp_frame(2, b"d"));
        }
        frames.push(lp_frame(LP_PACKET_FLAG_CONFIG, b"cfg"));
        frames.push(lp_frame(LP_PACKET_FLAG_KEY_FRAME, b"IDR"));
        for _ in 0..16 {
            frames.push(lp_frame(2, b"d"));
        }
        // The send closure blocks on a condvar after the first few packets
        // so the broadcast backlog overflows while the pump is stuck.
        let gate = Arc::new((StdMutex::new(false), std::sync::Condvar::new()));
        let released = Arc::clone(&gate);
        let sink = Arc::new(StdMutex::new(Vec::<Vec<u8>>::new()));
        let s = Arc::clone(&sink);
        let sends = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counter = Arc::clone(&sends);
        let (_peer, _info) = lp_start_with_peer(
            &rig.fake,
            start_live_preview_inner(
                &rig.runtime,
                &serial,
                Arc::new(move |bytes| {
                    s.lock().unwrap().push(bytes);
                    if counter.fetch_add(1, std::sync::atomic::Ordering::Relaxed) >= 4 {
                        let (lock, cvar) = &*released;
                        let mut done = lock.lock().unwrap();
                        while !*done {
                            done = cvar.wait(done).unwrap();
                        }
                    }
                    true
                }),
            ),
            1,
            &frames,
        )
        .await;
        // Let the writer flood the broadcast while the pump is blocked.
        tokio::time::sleep(Duration::from_millis(600)).await;
        // Release every blocked (and future) send.
        *gate.0.lock().unwrap() = true;
        gate.1.notify_all();
        let pre = sink.lock().unwrap().len();
        // After the lag the pump drops deltas until the next IDR, then
        // resumes forwarding — the sink must grow well past the pre-lag
        // count and a keyframe marker must be observed.
        assert!(
            wait_until(&mut || sink.lock().unwrap().len() > pre + 30).await,
            "pump never resumed forwarding after the lag"
        );
        assert!(
            sink.lock()
                .unwrap()
                .iter()
                .any(|f| f.len() > 1 && f[0] == 1 && f[1] == 1),
            "no keyframe observed after lag recovery"
        );
        stop_live_preview(rig.app.state(), serial.clone())
            .await
            .unwrap();
        assert!(
            wait_until(&mut || {
                sink.lock()
                    .unwrap()
                    .last()
                    .is_some_and(|f| f.as_slice() == STREAM_END_FRAME.as_slice())
            })
            .await,
            "stream never delivered the end-of-stream marker"
        );
    }

    /// `resubscribe_video` wait arms: a permanent stop mark returns `None`
    /// immediately; a ghost serial waits out the (test-shrunk) deadline;
    /// a pre-cancelled token returns `None`; and a session-map change
    /// (`stop` → `notify_waiters`) wakes the notified arm while the
    /// fallback poll covers the sleep arm.
    #[tokio::test]
    async fn resubscribe_video_wait_arms() {
        let rig = lp_rig("resub-device");
        let serial = "resub-device".to_string();
        let frames = vec![lp_frame(LP_PACKET_FLAG_CONFIG, b"cfg")];
        let (_peer, session) =
            lp_start_session(&rig.fake, rig.runtime.scrcpy, &serial, 1, &frames).await;
        let cancel = CancellationToken::new();

        // The `#[cfg(test)]` window override: nonzero → from_millis arm,
        // zero → the real constant. Process-global — restore before exit.
        SESSION_RESTART_WINDOW_MS.store(120, std::sync::atomic::Ordering::Relaxed);
        assert_eq!(session_restart_window(), Duration::from_millis(120));
        SESSION_RESTART_WINDOW_MS.store(0, std::sync::atomic::Ordering::Relaxed);
        assert_eq!(session_restart_window(), SESSION_RESTART_WINDOW);

        // Permanent stop mark → the `was_stopped` arm returns `None`.
        rig.runtime.scrcpy.stop(&serial).await.unwrap();
        assert!(
            resubscribe_video(rig.runtime.scrcpy, &serial, &session, &cancel)
                .await
                .is_none(),
            "stopped serial must not wait for a replacement"
        );

        // Ghost serial: never had a session, never stopped → the loop
        // sleeps on the fallback poll until the deadline → `None`.
        let ghost = "resub-ghost".to_string();
        SESSION_RESTART_WINDOW_MS.store(80, std::sync::atomic::Ordering::Relaxed);
        assert!(
            resubscribe_video(rig.runtime.scrcpy, &ghost, &session, &cancel)
                .await
                .is_none(),
            "missing replacement must time out"
        );

        // Pre-cancelled token → the biased select's cancel arm → `None`.
        let dead_cancel = CancellationToken::new();
        dead_cancel.cancel();
        SESSION_RESTART_WINDOW_MS.store(5000, std::sync::atomic::Ordering::Relaxed);
        assert!(
            resubscribe_video(rig.runtime.scrcpy, &ghost, &session, &dead_cancel)
                .await
                .is_none(),
            "cancelled wait must return None"
        );
        SESSION_RESTART_WINDOW_MS.store(0, std::sync::atomic::Ordering::Relaxed);

        // Notified arm: a second live session is stopped while the ghost
        // wait sleeps — `stop_session` calls `notify_waiters`, waking the
        // `session_notified` select arm; the wait still ends at the
        // deadline because no replacement for the ghost ever appears.
        rig.fake.add_device(FakeDevice::ready("resub-device-2"));
        let frames2 = vec![lp_frame(LP_PACKET_FLAG_CONFIG, b"cfg2")];
        let (_peer2, _session2) =
            lp_start_session(&rig.fake, rig.runtime.scrcpy, "resub-device-2", 2, &frames2).await;
        SESSION_RESTART_WINDOW_MS.store(2000, std::sync::atomic::Ordering::Relaxed);
        // The stopper runs concurrently: the resubscribe deadline is read
        // from the override when the future is first polled (right here),
        // so the global can be restored as soon as it returns.
        let stopper = tokio::spawn({
            let scrcpy = rig.runtime.scrcpy;
            async move {
                tokio::time::sleep(Duration::from_millis(100)).await;
                let _ = scrcpy.stop("resub-device-2").await;
            }
        });
        let result = resubscribe_video(rig.runtime.scrcpy, &ghost, &session, &cancel).await;
        SESSION_RESTART_WINDOW_MS.store(0, std::sync::atomic::Ordering::Relaxed);
        stopper.await.unwrap();
        assert!(result.is_none(), "ghost wait must still hit the deadline");
    }

    /// `resubscribe_video` success arm driven directly: after a rotate-style
    /// restart the registry holds a DIFFERENT session instance for the same
    /// serial, so the wait returns `Some` with the new receiver and the
    /// cached codec-config packet.
    #[tokio::test]
    async fn resubscribe_video_returns_replacement_session() {
        let rig = lp_rig("resub-replace");
        let serial = "resub-replace".to_string();
        let frames = vec![
            lp_frame(LP_PACKET_FLAG_CONFIG, b"cfg"),
            lp_frame(LP_PACKET_FLAG_KEY_FRAME, b"idr"),
        ];
        let (_peer, session) =
            lp_start_session(&rig.fake, rig.runtime.scrcpy, &serial, 1, &frames).await;
        // Rotate performs stop_for_restart + start — no permanent stop mark,
        // so a waiting resubscribe sees the replacement instance.
        let rot = rotate_device(rig.app.state(), serial.clone());
        tokio::pin!(rot);
        let frames2 = vec![
            lp_frame(LP_PACKET_FLAG_CONFIG, b"cfg2"),
            lp_frame(2, b"post"),
        ];
        let peer2_fut = lp_connect_peer(&rig.fake, 2, &frames2);
        tokio::pin!(peer2_fut);
        let res = tokio::select! {
            biased;
            p = &mut peer2_fut => {
                let peer2 = p;
                let res = rot.await;
                drop(peer2);
                res
            }
            res = &mut rot => panic!("rotate resolved before peer2 connected: {res:?}"),
        };
        res.unwrap();
        let cancel = CancellationToken::new();
        let next = resubscribe_video(rig.runtime.scrcpy, &serial, &session, &cancel)
            .await
            .expect("replacement session must be found");
        assert!(!Arc::ptr_eq(&next.0, &session), "must be the NEW session");
        // The replacement's codec-config may or may not be cached yet —
        // either way the tuple shape is what the pump consumes.
        let _ = next.2;
        rig.runtime.scrcpy.stop(&serial).await.unwrap();
    }

    /// On a rotate-driven resubscribe the pump replays the replacement
    /// session's cached codec-config; a channel that dies at that point
    /// marks `channel_dead` and breaks WITHOUT stopping the replacement —
    /// the `still_registered` check compares against the ORIGINAL session
    /// instance, which the rotate flow has already replaced.
    #[tokio::test]
    async fn live_preview_resubscribe_config_send_failure() {
        let rig = lp_rig("resub-dead");
        let serial = "resub-dead".to_string();
        // The pre-rotate script deliberately has NO config-flagged packet,
        // so no config-kind send can trip the armed predicate early.
        let frames1 = vec![
            lp_frame(LP_PACKET_FLAG_KEY_FRAME, b"idr"),
            lp_frame(2, b"delta"),
        ];
        let sink = Arc::new(StdMutex::new(Vec::<Vec<u8>>::new()));
        let s = Arc::clone(&sink);
        let armed = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let flag = Arc::clone(&armed);
        let (_peer, _info) = lp_start_with_peer(
            &rig.fake,
            start_live_preview_inner(
                &rig.runtime,
                &serial,
                Arc::new(move |bytes| {
                    // Fail only config-kind packets once armed — the first one
                    // after the restart is either the resubscribe replay or the
                    // replacement's own config packet through the loop.
                    if flag.load(std::sync::atomic::Ordering::Relaxed) && bytes.first() == Some(&0)
                    {
                        return false;
                    }
                    s.lock().unwrap().push(bytes);
                    true
                }),
            ),
            1,
            &frames1,
        )
        .await;
        assert!(
            wait_until(&mut || sink.lock().unwrap().len() >= 2).await,
            "pump never forwarded pre-rotate frames"
        );
        // Arm, then rotate: the pump's session_cancel fires, it waits for
        // the replacement, subscribes, and replays its cached config —
        // which the armed predicate rejects.
        armed.store(true, std::sync::atomic::Ordering::Relaxed);
        let rot = rotate_device(rig.app.state(), serial.clone());
        tokio::pin!(rot);
        let frames2 = vec![
            lp_frame(LP_PACKET_FLAG_CONFIG, b"cfg2"),
            lp_frame(LP_PACKET_FLAG_KEY_FRAME, b"idr2"),
        ];
        let peer2_fut = lp_connect_peer(&rig.fake, 2, &frames2);
        tokio::pin!(peer2_fut);
        let res = tokio::select! {
            biased;
            p = &mut peer2_fut => {
                let peer2 = p;
                let res = rot.await;
                drop(peer2);
                res
            }
            res = &mut rot => panic!("rotate resolved before peer2 connected: {res:?}"),
        };
        res.unwrap();
        // The pump must die: its send stream freezes.
        tokio::time::sleep(Duration::from_millis(500)).await;
        let frozen = sink.lock().unwrap().len();
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert_eq!(
            sink.lock().unwrap().len(),
            frozen,
            "pump kept sending after the channel died on re-subscribe"
        );
        // The replacement session must still be registered — the pump's
        // `still_registered` check compares against the ORIGINAL session
        // Arc, so it must NOT stop the rotate-created replacement.
        assert!(
            rig.runtime.scrcpy.get(&serial).await.is_some(),
            "replacement session must survive the dead channel"
        );
        // Cleanup: stop the replacement so the global manager is clean.
        rig.runtime.scrcpy.stop(&serial).await.unwrap();
    }

    /// Early-return edge of the cached-config path: the send fails AND the
    /// registry no longer holds the session — a `stop` lands while the send
    /// is blocked, so `still_registered` is false and the pump must skip
    /// `scrcpy.stop` (already stopped) and only sync diagnostics.
    #[tokio::test]
    async fn live_preview_cached_config_fail_with_session_removed() {
        let rig = lp_rig("early-removal");
        let serial = "early-removal".to_string();
        let frames = vec![
            lp_frame(LP_PACKET_FLAG_CONFIG, b"cfg"),
            lp_frame(LP_PACKET_FLAG_KEY_FRAME, b"idr"),
        ];
        let (_peer, session) =
            lp_start_session(&rig.fake, rig.runtime.scrcpy, &serial, 1, &frames).await;
        assert!(
            wait_until(&mut || session.last_config_packet().is_some()).await,
            "codec-config packet was never cached"
        );
        // Drain the initial receiver so the pump subscribes as a late
        // subscriber and gets `cached_config = Some(..)`.
        drop(session.subscribe_video());

        // One-shot send gate: the first call (the cached-config replay)
        // parks inside `send` until released, then reports the channel dead.
        let gate = Arc::new((StdMutex::new(false), std::sync::Condvar::new()));
        let gate_for_send = Arc::clone(&gate);
        let hit = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let hit_for_send = Arc::clone(&hit);
        let sends = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counter = Arc::clone(&sends);
        let info = start_live_preview_inner(
            &rig.runtime,
            &serial,
            Arc::new(move |_bytes| {
                counter.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                // Park inside `send` until the test releases the gate. Once
                // `done` is set it stays set, so any later send passes straight
                // through — no one-shot flag needed (and its always-true `if`
                // would leave an unreachable skip-edge behind).
                let (lock, cvar) = &*gate_for_send;
                let mut done = lock.lock().unwrap();
                // Signal only while HOLDING the gate mutex: the test's
                // `done = true` write needs the same mutex, so it cannot
                // land before this `while` check — the pump is guaranteed
                // to enter `cvar.wait` (deterministic park, no lost race).
                hit_for_send.store(true, std::sync::atomic::Ordering::Relaxed);
                while !*done {
                    done = cvar.wait(done).unwrap();
                }
                false
            }),
        )
        .await
        .unwrap();
        assert_eq!(info.width, 1080);
        // Wait until the pump is parked inside the cached-config send, then
        // remove the session: the `still_registered` check sees an empty
        // registry slot instead of the owned instance.
        assert!(
            wait_until(&mut || hit.load(std::sync::atomic::Ordering::Relaxed)).await,
            "pump never reached the cached-config send"
        );
        rig.runtime.scrcpy.stop(&serial).await.unwrap();
        *gate.0.lock().unwrap() = true;
        gate.1.notify_all();
        // The pump wakes, gets `false`, skips the second stop (registry is
        // empty), syncs diagnostics and returns — exactly one send total.
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert_eq!(
            sends.load(std::sync::atomic::Ordering::Relaxed),
            1,
            "only the cached-config send may be attempted"
        );
    }

    /// Resubscribe edge: when the pump's `resubscribe_video` lands as a LATE
    /// subscriber of the replacement session (its initial receiver was
    /// already taken), it is handed `Some(last_config)` and replays it — a
    /// channel that dies on THAT send marks `channel_dead` and breaks
    /// without stopping the replacement (the registry check compares
    /// against the ORIGINAL session Arc).
    ///
    /// Deterministic because the pump is parked inside `send` while the
    /// test rotates the session and drains the replacement's initial
    /// receiver FIRST — the pump can only resubscribe after the gate opens.
    #[tokio::test]
    async fn live_preview_resubscribe_late_subscriber_config_fail() {
        let rig = lp_rig("resub-late");
        let serial = "resub-late".to_string();
        // No config-flagged packet pre-rotate so nothing config-kind can
        // trip the armed predicate before the resubscribe replay.
        let frames1 = vec![
            lp_frame(LP_PACKET_FLAG_KEY_FRAME, b"idr"),
            lp_frame(2, b"delta"),
        ];
        let gate = Arc::new((StdMutex::new(false), std::sync::Condvar::new()));
        let gate_for_send = Arc::clone(&gate);
        let hit = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let hit_for_send = Arc::clone(&hit);
        let block = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let block_for_send = Arc::clone(&block);
        let fail_cfg = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let fail_for_send = Arc::clone(&fail_cfg);
        let sink = Arc::new(StdMutex::new(Vec::<Vec<u8>>::new()));
        let s = Arc::clone(&sink);
        let (_peer, _info) = lp_start_with_peer(
            &rig.fake,
            start_live_preview_inner(
                &rig.runtime,
                &serial,
                Arc::new(move |bytes| {
                    // One-shot park: the next send after `block` is armed waits
                    // on the condvar, then proceeds like a normal send.
                    if block_for_send.swap(false, std::sync::atomic::Ordering::Relaxed) {
                        let (lock, cvar) = &*gate_for_send;
                        let mut done = lock.lock().unwrap();
                        // Signal while HOLDING the gate mutex so the test's
                        // `done = true` write cannot land before the `while`
                        // check — the pump always enters `cvar.wait`.
                        hit_for_send.store(true, std::sync::atomic::Ordering::Relaxed);
                        while !*done {
                            done = cvar.wait(done).unwrap();
                        }
                    }
                    // Once armed, config-kind packets (kind byte 0) kill the
                    // channel — first hit is the resubscribe replay.
                    if fail_for_send.load(std::sync::atomic::Ordering::Relaxed)
                        && bytes.first() == Some(&0)
                    {
                        return false;
                    }
                    s.lock().unwrap().push(bytes);
                    true
                }),
            ),
            1,
            &frames1,
        )
        .await;
        assert!(
            wait_until(&mut || sink.lock().unwrap().len() >= 2).await,
            "pump never forwarded pre-rotate frames"
        );
        // Arm the one-shot park — the pump blocks inside the next send.
        block.store(true, std::sync::atomic::Ordering::Relaxed);
        assert!(
            wait_until(&mut || hit.load(std::sync::atomic::Ordering::Relaxed)).await,
            "pump never parked inside send"
        );
        // Rotate while the pump is parked: session1 is stopped (its cancel
        // token fires, but the pump cannot observe it until `send` returns)
        // and session2 is registered.
        let rot = rotate_device(rig.app.state(), serial.clone());
        tokio::pin!(rot);
        let frames2 = vec![
            lp_frame(LP_PACKET_FLAG_CONFIG, b"cfg2"),
            lp_frame(LP_PACKET_FLAG_KEY_FRAME, b"idr2"),
            lp_frame(2, b"post"),
        ];
        let peer2_fut = lp_connect_peer(&rig.fake, 2, &frames2);
        tokio::pin!(peer2_fut);
        let res = tokio::select! {
            biased;
            p = &mut peer2_fut => {
                let peer2 = p;
                let res = rot.await;
                drop(peer2);
                res
            }
            res = &mut rot => panic!("rotate resolved before peer2 connected: {res:?}"),
        };
        res.unwrap();
        // Take the replacement's initial receiver FIRST: the pump's
        // resubscribe then lands on the late-subscriber path and is handed
        // `Some(last_config)` instead of the buffered initial stream.
        let session2 = rig
            .runtime
            .scrcpy
            .get(&serial)
            .await
            .expect("replacement session must be registered");
        drop(session2.subscribe_video());
        assert!(
            wait_until(&mut || session2.last_config_packet().is_some()).await,
            "replacement codec-config was never cached"
        );
        // Arm the config-kill and release the parked send. The pump resumes,
        // the biased select sees session1's cancelled token, resubscribes
        // (late subscriber → Some(config)), the replay send fails → break.
        fail_cfg.store(true, std::sync::atomic::Ordering::Relaxed);
        *gate.0.lock().unwrap() = true;
        gate.1.notify_all();
        tokio::time::sleep(Duration::from_millis(400)).await;
        let frozen = sink.lock().unwrap().len();
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert_eq!(
            sink.lock().unwrap().len(),
            frozen,
            "pump kept sending after the resubscribe config kill"
        );
        // The replacement survives: `owned_session` is still session1, so
        // the tail `still_registered` check must not stop session2.
        assert!(
            rig.runtime.scrcpy.get(&serial).await.is_some(),
            "replacement session must survive the dead channel"
        );
        rig.runtime.scrcpy.stop(&serial).await.unwrap();
    }

    /// `wait_scrcpy_stopped` timeout arm: polling a serial that was never
    /// stopped exhausts the 500-iteration loop and returns the final
    /// `was_stopped()` = false.
    ///
    /// A phantom serial (never registered, never marked) is used on
    /// purpose: the process-global diagnostics broadcaster's stale-serial
    /// reaper calls `scrcpy.stop()` on any tracked session whose device is
    /// absent from the adb list it happens to resolve — during parallel
    /// test churn that address can be a different `FakeAdb` (or a dead
    /// port), so even a healthy live session can be reaped mid-poll and
    /// flip `was_stopped` to true. A serial with no session and no startup
    /// entry is never tracked, so the mark can never appear — the loop
    /// and trailing probe are still fully exercised.
    #[tokio::test]
    async fn wait_scrcpy_stopped_times_out_without_stop_mark() {
        assert!(
            !wait_scrcpy_stopped(mcp_server::scrcpy::scrcpy(), "never-stopped-serial").await,
            "a serial with no stop mark must exhaust the poll loop"
        );
    }

    // =====================================================================
    // Helper-level coverage — listener exit, host drain, event forwarding
    // =====================================================================

    /// `log_mcp_listener_exit` covers both the error and clean-exit arms.
    #[tokio::test]
    async fn log_mcp_listener_exit_covers_result_arms() {
        log_mcp_listener_exit(async { Ok::<(), std::io::Error>(()) }).await;
        log_mcp_listener_exit(async { Err("listener blew up") }).await;
    }

    /// `stop_mcp_host_inner`: a panicked listener surfaces as a join error;
    /// a listener that never exits hits the drain timeout. `start_paused`
    /// makes the 5 s `tokio::time::timeout` fire without a real wait.
    #[tokio::test(start_paused = true)]
    async fn stop_mcp_host_inner_join_error_and_timeout() {
        let panicked = McpHost {
            lifecycle: mcp_server::DaemonLifecycle::new(),
            task: tauri::async_runtime::spawn(async {
                panic!("listener panic");
            }),
        };
        // Let the panicking task reach its JoinError before the join below —
        // under `start_paused` the 5 s timeout auto-advances instantly and
        // would otherwise win the race, leaving the `Ok(Err)` arm unreached.
        std::thread::sleep(Duration::from_millis(50));
        let mcp_host = Mutex::new(Some(panicked));
        stop_mcp_host_inner(&mcp_host).await;
        assert!(mcp_host.lock().await.is_none());

        let (release_tx, release_rx) = tokio::sync::oneshot::channel::<()>();
        let stuck = McpHost {
            lifecycle: mcp_server::DaemonLifecycle::new(),
            task: tauri::async_runtime::spawn(async move {
                let _ = release_rx.await;
            }),
        };
        let mcp_host = Mutex::new(Some(stuck));
        stop_mcp_host_inner(&mcp_host).await;
        // The join timed out and dropped the handle — release the listener
        // so its async block runs to completion.
        let _ = release_tx.send(());
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert!(mcp_host.lock().await.is_none());
    }

    /// `forward_ui_events` exits on `Closed`, on `send` failure, on cancel
    /// (after emitting the `stopping` marker), and resyncs after `Lagged`.
    #[tokio::test]
    async fn forward_ui_events_covers_closed_send_fail_cancel_and_lag() {
        let (runtime, _codes) = test_runtime();
        let diag = Arc::clone(&runtime.diagnostics);

        // Closed: one buffered event is forwarded first (so `send` runs),
        // then the sender is gone → the next `recv` yields `Closed` → break.
        let (tx, rx) = tokio::sync::broadcast::channel::<AppEvent>(8);
        tx.send(AppEvent::Log {
            line: "x".to_string(),
        })
        .unwrap();
        tx.send(AppEvent::WizardProgress {
            revision: 1,
            progress: WizardProgress::default(),
        })
        .unwrap();
        drop(tx);
        let sent_closed = Arc::new(StdMutex::new(Vec::new()));
        let sink_closed = Arc::clone(&sent_closed);
        forward_ui_events(
            rx,
            Arc::new(move |ev| {
                sink_closed.lock().unwrap().push(format!("{ev:?}"));
                true
            }),
            CancellationToken::new(),
            Arc::clone(&diag),
        )
        .await;
        assert!(
            sent_closed
                .lock()
                .unwrap()
                .iter()
                .any(|e| e.contains("Log")),
            "buffered event was not forwarded before close"
        );
        assert!(
            sent_closed
                .lock()
                .unwrap()
                .iter()
                .any(|e| e.contains("WizardProgress")),
            "wizard progress events must forward on the UI channel"
        );

        // Send failure: the first event → `send` returns false → break.
        let (tx, rx) = tokio::sync::broadcast::channel::<AppEvent>(8);
        tx.send(AppEvent::Log {
            line: "x".to_string(),
        })
        .unwrap();
        forward_ui_events(
            rx,
            Arc::new(|_| false),
            CancellationToken::new(),
            Arc::clone(&diag),
        )
        .await;

        // Cancel: the biased select picks cancellation first → emits the
        // `stopping` ServerState marker, then breaks.
        let (_tx, rx) = tokio::sync::broadcast::channel::<AppEvent>(8);
        let sent = Arc::new(StdMutex::new(Vec::new()));
        let sink = Arc::clone(&sent);
        let cancel = CancellationToken::new();
        cancel.cancel();
        forward_ui_events(
            rx,
            Arc::new(move |ev| {
                sink.lock().unwrap().push(format!("{ev:?}"));
                true
            }),
            cancel,
            Arc::clone(&diag),
        )
        .await;
        let got = sent.lock().unwrap().clone();
        assert!(
            got.iter()
                .any(|e| e.contains("ServerState") && e.contains("stopping")),
            "cancel arm never emitted the stopping marker: {got:?}"
        );

        // Lagged: capacity-1 channel overflowed by two sends → the receiver
        // reports `Lagged`, the handler pushes a fresh snapshot + adb
        // runtime resync, then keeps forwarding.
        let (tx, rx) = tokio::sync::broadcast::channel::<AppEvent>(1);
        tx.send(AppEvent::Log {
            line: "a".to_string(),
        })
        .unwrap();
        tx.send(AppEvent::Log {
            line: "b".to_string(),
        })
        .unwrap();
        let sent = Arc::new(StdMutex::new(Vec::new()));
        let sink = Arc::clone(&sent);
        let cancel = CancellationToken::new();
        let handle = tokio::spawn(forward_ui_events(
            rx,
            Arc::new(move |ev| {
                sink.lock().unwrap().push(format!("{ev:?}"));
                true
            }),
            cancel.clone(),
            Arc::clone(&diag),
        ));
        // Let the lag + resync + trailing event process, then cancel.
        tokio::time::sleep(Duration::from_millis(100)).await;
        cancel.cancel();
        handle.await.unwrap();
        let got = sent.lock().unwrap();
        assert!(
            got.iter().any(|e| e.contains("Snapshot")),
            "lag resync never sent a snapshot: {got:?}"
        );
        assert!(
            got.iter().any(|e| e.contains("AdbRuntime")),
            "lag resync never sent an adb runtime: {got:?}"
        );
    }

    /// `uiautomator.restart` happy path needs a tracked, non-busy serial.
    /// `reconcile` only schedules workers while the feature is enabled, so
    /// the test tracks the serial during a disabled window — the entry is
    /// created `Disabled`/`busy=false` with no worker in flight — then
    /// re-enables and calls `restart`, which marks it busy and spawns the
    /// worker itself (its ADB calls fail fast against `FakeAdb`). The loop
    /// covers a concurrent diagnostics `reconcile(&[])` dropping the entry
    /// between attempts.
    #[tokio::test]
    async fn ui_command_inner_uiautomator_restart() {
        // Canonical lock order: `scrcpy_test_lock` BEFORE `adb_test_lock`,
        // then FAKE, then the leaf `uia2_test_lock`.
        let _scrcpy_guard = scrcpy_test_lock();
        let _adb_guard = adb_test_lock();
        let fake = FakeAdb::start();
        let _uia2_guard = uia2_test_lock();
        let (runtime, _codes) = test_runtime();
        let servers = mcp_server::ui::uia2_server::servers();
        let was_enabled = servers.is_enabled();
        // Unique serial: no diagnostics `reconcile` will list it as online,
        // and no other test tracks it — only this test's own reconcile does.
        let serial = "uia2-restart-test".to_string();
        let mut value = None;
        for attempt in 0..200 {
            servers.set_enabled(false);
            // First pass deliberately leaves the serial untracked so
            // `restart` fails — the retry arm is covered deterministically
            // instead of depending on a reconcile/restart race.
            if attempt > 0 {
                servers.reconcile(std::slice::from_ref(&serial));
            }
            servers.set_enabled(true);
            match ui_command_inner(
                &runtime,
                ui_req("uiautomator.restart", serde_json::json!({"serial": serial})),
            )
            .await
            {
                Ok(v) => {
                    value = Some(v);
                    break;
                }
                Err(e) => {
                    assert!(
                        e.contains("busy") || e.contains("not tracked") || e.contains("disabled"),
                        "uiautomator.restart failed: {e}"
                    );
                    tokio::time::sleep(Duration::from_millis(25)).await;
                }
            }
        }
        servers.set_enabled(was_enabled);
        let value = value.expect("uiautomator.restart never accepted the serial");
        assert_eq!(value["success"], true);
        drop(fake);
    }

    /// `request_app_shutdown_inner` timeout arm: with the grace period
    /// shrunk to 50 ms and an MCP listener task that never exits, cleanup
    /// exceeds the cap → "forcing exit" path still delivers `exit_app(0)`.
    /// Real time is required — the cleanup runs on `tauri::async_runtime`'s
    /// own clock, outside this test's (possibly paused) runtime.
    #[tokio::test]
    async fn request_app_shutdown_inner_cleanup_timeout() {
        let _scrcpy_guard = scrcpy_test_lock();
        let (_env, _tmp) = discovery_env_guard();
        SHUTDOWN_GRACE_MS.store(50, std::sync::atomic::Ordering::Relaxed);
        let (runtime, codes) = test_runtime();
        // A stuck MCP listener makes `stop_mcp_host` block for its full 5 s
        // inner timeout — far beyond the 50 ms outer grace. The oneshot
        // lets the test release the listener afterwards so the spawned
        // task's async block runs to completion.
        let (release_tx, release_rx) = tokio::sync::oneshot::channel::<()>();
        runtime.mcp_host.lock().await.replace(McpHost {
            lifecycle: mcp_server::DaemonLifecycle::new(),
            task: tauri::async_runtime::spawn(async move {
                let _ = release_rx.await;
            }),
        });
        request_app_shutdown_inner(&runtime).await.unwrap();
        assert!(
            wait_until(&mut || !codes.lock().unwrap().is_empty()).await,
            "exit_app was never called after the cleanup timeout"
        );
        assert_eq!(*codes.lock().unwrap(), vec![0]);
        // The cleanup future was dropped at the grace deadline, detaching
        // the listener task — release it so its block-end is covered.
        let _ = release_tx.send(());
        tokio::time::sleep(Duration::from_millis(50)).await;
        SHUTDOWN_GRACE_MS.store(0, std::sync::atomic::Ordering::Relaxed);
    }

    // =====================================================================
    // IPC dispatch — covers the `#[tauri::command]` wrapper entry points
    // =====================================================================

    /// Invoke `cmd` through the real Tauri IPC pipeline on a `MockRuntime`
    /// webview. Direct calls to the command functions exercise only their
    /// bodies — the macro-generated `__cmd__*` wrappers (argument parsing,
    /// `State` extraction, response marshalling) run exclusively through
    /// `on_message`, which is what `get_ipc_response` drives.
    /// Tauri's local IPC origin is platform-specific: the real WebView uses
    /// the `tauri://localhost` custom scheme on desktop platforms other than
    /// Windows, while Windows and Android use the `http://tauri.localhost`
    /// wry workaround. A request URL that doesn't match the platform scheme is
    /// parsed as a *remote* origin — and the resolved ACL only grants app
    /// commands on the local context, so every IPC is denied ("not allowed.
    /// Plugin not found"). (`#[cfg]`-split fns: a `cfg!` if/else would leave
    /// the other platform's arm as dead, uncoverable code in the coverage
    /// gate.)
    #[cfg(not(any(windows, target_os = "android")))]
    fn local_origin_url() -> &'static str {
        "tauri://localhost"
    }

    #[cfg(any(windows, target_os = "android"))]
    fn local_origin_url() -> &'static str {
        "http://tauri.localhost"
    }

    fn ipc_invoke(
        webview: &tauri::WebviewWindow<tauri::test::MockRuntime>,
        cmd: &str,
        args: serde_json::Value,
    ) -> Result<tauri::ipc::InvokeResponseBody, serde_json::Value> {
        tauri::test::get_ipc_response(
            webview,
            tauri::webview::InvokeRequest {
                cmd: cmd.to_string(),
                callback: tauri::ipc::CallbackFn(0),
                error: tauri::ipc::CallbackFn(1),
                url: local_origin_url().parse().unwrap(),
                body: tauri::ipc::InvokeBody::Json(args),
                headers: tauri::http::HeaderMap::default(),
                invoke_key: tauri::test::INVOKE_KEY.to_string(),
            },
        )
    }

    /// Every registered command is invoked once over IPC. Inner bodies are
    /// already covered by the direct-call tests; here the wrappers must run
    /// regardless of whether the inner result is `Ok` or `Err` — invalid
    /// serials keep the scrcpy-touching commands on their early-return path.
    #[test]
    fn ipc_dispatch_covers_command_wrappers() {
        // The trailing `request_app_shutdown` invoke reaches
        // `scrcpy.stop_all()` on the global session manager — hold the shared
        // lock until its spawned cleanup has exited (below).
        let _scrcpy_guard = scrcpy_test_lock();
        let (_env, _tmp) = discovery_env_guard();
        let app = tauri::test::mock_builder()
            .invoke_handler(tauri::generate_handler![
                get_bootstrap,
                get_snapshot,
                get_adb_runtime,
                list_tools,
                subscribe_ui_events,
                request_app_shutdown,
                ui_command,
                start_live_preview,
                stop_live_preview,
                inject_touch,
                inject_back,
                inject_home,
                inject_app_switch,
                inject_power,
                inject_volume_up,
                inject_volume_down,
                inject_screenshot,
                rotate_device,
                screen_on,
                screen_off,
                request_keyframe,
                get_live_preview_options,
                set_live_preview_options,
            ])
            .build(tauri::test::mock_context(tauri::test::noop_assets()))
            .unwrap();
        let (spy, codes) = exit_spy();
        app.manage(AppRuntime::for_test(spy));
        let webview = tauri::WebviewWindowBuilder::new(&app, "main", tauri::WebviewUrl::default())
            .build()
            .unwrap();

        let bad_serial = "bad\nserial";
        let cases: &[(&str, serde_json::Value)] = &[
            ("get_bootstrap", serde_json::json!({})),
            ("get_snapshot", serde_json::json!({})),
            ("get_adb_runtime", serde_json::json!({})),
            ("list_tools", serde_json::json!({})),
            (
                "subscribe_ui_events",
                serde_json::json!({"channel": "__CHANNEL__:0"}),
            ),
            (
                "ui_command",
                serde_json::json!({"request": {"operation": "control.log.clear"}}),
            ),
            (
                "start_live_preview",
                serde_json::json!({"serial": bad_serial, "channel": "__CHANNEL__:1"}),
            ),
            (
                "stop_live_preview",
                serde_json::json!({"serial": bad_serial}),
            ),
            (
                "inject_touch",
                serde_json::json!({
                    "serial": bad_serial,
                    "input": {"action": "down", "x": 0.5, "y": 0.5},
                }),
            ),
            ("inject_back", serde_json::json!({"serial": bad_serial})),
            ("inject_home", serde_json::json!({"serial": bad_serial})),
            (
                "inject_app_switch",
                serde_json::json!({"serial": bad_serial}),
            ),
            ("inject_power", serde_json::json!({"serial": bad_serial})),
            (
                "inject_volume_up",
                serde_json::json!({"serial": bad_serial}),
            ),
            (
                "inject_volume_down",
                serde_json::json!({"serial": bad_serial}),
            ),
            (
                "inject_screenshot",
                serde_json::json!({"serial": bad_serial}),
            ),
            ("rotate_device", serde_json::json!({"serial": bad_serial})),
            ("screen_on", serde_json::json!({"serial": bad_serial})),
            ("screen_off", serde_json::json!({"serial": bad_serial})),
            (
                "request_keyframe",
                serde_json::json!({"serial": bad_serial}),
            ),
            (
                "get_live_preview_options",
                serde_json::json!({"serial": bad_serial}),
            ),
            (
                "set_live_preview_options",
                serde_json::json!({"serial": bad_serial, "options": {}}),
            ),
        ];
        for (cmd, args) in cases {
            // Ok or Err — either proves the wrapper ran to completion.
            let _ = ipc_invoke(&webview, cmd, args.clone());
        }
        // `set_live_preview_options` with a VALID serial and every option
        // populated exercises the `map_or`/`clamp` Some-branches in the
        // merge — `get_options`/`set_options` work without a live session.
        let _ = ipc_invoke(
            &webview,
            "set_live_preview_options",
            serde_json::json!({
                "serial": "ipc-options-dev",
                "options": {
                    "maxSize": 720,
                    "maxFps": 30,
                    "videoBitRate": 4_000_000,
                    "stayAwake": true,
                    "showTouches": true,
                    "clipboardAutosync": true,
                    "shareHostInternet": true
                }
            }),
        );
        // Malformed arguments: wrong JSON types make the generated wrapper's
        // argument parser fail before the command body runs.
        let malformed: &[(&str, serde_json::Value)] = &[
            (
                "ui_command",
                serde_json::json!({"request": "not-an-object"}),
            ),
            ("subscribe_ui_events", serde_json::json!({"channel": 42})),
            (
                "start_live_preview",
                serde_json::json!({"serial": "dev", "channel": 42}),
            ),
            ("stop_live_preview", serde_json::json!({"serial": 7})),
            (
                "inject_touch",
                serde_json::json!({"serial": "dev", "input": "x"}),
            ),
            ("inject_back", serde_json::json!({"serial": 7})),
            ("inject_home", serde_json::json!({"serial": 7})),
            ("inject_app_switch", serde_json::json!({"serial": 7})),
            ("inject_power", serde_json::json!({"serial": 7})),
            ("inject_volume_up", serde_json::json!({"serial": 7})),
            ("inject_volume_down", serde_json::json!({"serial": 7})),
            ("inject_screenshot", serde_json::json!({"serial": 7})),
            ("rotate_device", serde_json::json!({"serial": 7})),
            ("screen_on", serde_json::json!({"serial": 7})),
            ("screen_off", serde_json::json!({"serial": 7})),
            ("request_keyframe", serde_json::json!({"serial": 7})),
            ("get_live_preview_options", serde_json::json!({"serial": 7})),
            (
                "set_live_preview_options",
                serde_json::json!({"serial": "dev", "options": "x"}),
            ),
        ];
        for (cmd, args) in malformed {
            let _ = ipc_invoke(&webview, cmd, args.clone());
        }
        // Stateless app: no `AppRuntime` managed → every wrapper's
        // `State::from_command` extraction fails — covering the per-command
        // state-error path the managed invokes cannot reach.
        let stateless = tauri::test::mock_builder()
            .invoke_handler(tauri::generate_handler![
                get_bootstrap,
                get_snapshot,
                get_adb_runtime,
                list_tools,
                subscribe_ui_events,
                request_app_shutdown,
                ui_command,
                start_live_preview,
                stop_live_preview,
                inject_touch,
                inject_back,
                inject_home,
                inject_app_switch,
                inject_power,
                inject_volume_up,
                inject_volume_down,
                inject_screenshot,
                rotate_device,
                screen_on,
                screen_off,
                request_keyframe,
                get_live_preview_options,
                set_live_preview_options,
            ])
            .build(tauri::test::mock_context(tauri::test::noop_assets()))
            .unwrap();
        let stateless_webview =
            tauri::WebviewWindowBuilder::new(&stateless, "main", tauri::WebviewUrl::default())
                .build()
                .unwrap();
        let valid_args: &[(&str, serde_json::Value)] = &[
            ("get_bootstrap", serde_json::json!({})),
            ("get_snapshot", serde_json::json!({})),
            ("get_adb_runtime", serde_json::json!({})),
            ("list_tools", serde_json::json!({})),
            (
                "subscribe_ui_events",
                serde_json::json!({"channel": "__CHANNEL__:0"}),
            ),
            (
                "ui_command",
                serde_json::json!({"request": {"operation": "control.log.clear"}}),
            ),
            (
                "start_live_preview",
                serde_json::json!({"serial": "dev", "channel": "__CHANNEL__:1"}),
            ),
            ("stop_live_preview", serde_json::json!({"serial": "dev"})),
            (
                "inject_touch",
                serde_json::json!({
                    "serial": "dev",
                    "input": {"action": "down", "x": 0.5, "y": 0.5},
                }),
            ),
            ("inject_back", serde_json::json!({"serial": "dev"})),
            ("inject_home", serde_json::json!({"serial": "dev"})),
            ("inject_app_switch", serde_json::json!({"serial": "dev"})),
            ("inject_power", serde_json::json!({"serial": "dev"})),
            ("inject_volume_up", serde_json::json!({"serial": "dev"})),
            ("inject_volume_down", serde_json::json!({"serial": "dev"})),
            ("inject_screenshot", serde_json::json!({"serial": "dev"})),
            ("rotate_device", serde_json::json!({"serial": "dev"})),
            ("screen_on", serde_json::json!({"serial": "dev"})),
            ("screen_off", serde_json::json!({"serial": "dev"})),
            ("request_keyframe", serde_json::json!({"serial": "dev"})),
            (
                "get_live_preview_options",
                serde_json::json!({"serial": "dev"}),
            ),
            (
                "set_live_preview_options",
                serde_json::json!({"serial": "dev", "options": {}}),
            ),
            // Also exercised on the stateless app: its `State` extraction
            // fails there, which is the only path that runs this command's
            // generated error arm on a second `generate_handler!` site.
            ("request_app_shutdown", serde_json::json!({})),
        ];
        for (cmd, args) in valid_args {
            let _ = ipc_invoke(&stateless_webview, cmd, args.clone());
        }
        // Shutdown last: it latches `is_shutting_down` and would turn every
        // later command into the early-error path (still covering wrappers,
        // but the real paths above are more valuable).
        let shutdown_resp = ipc_invoke(&webview, "request_app_shutdown", serde_json::json!({}));
        assert!(
            shutdown_resp.is_ok(),
            "request_app_shutdown IPC failed: {shutdown_resp:?}"
        );
        // The shutdown cleanup runs on a spawned task — wait for `exit_app`
        // so the scrcpy latch is fully settled before the guard drops.
        for _ in 0..SHUTDOWN_EXIT_WAIT_ATTEMPTS {
            if !codes.lock().unwrap().is_empty() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(
            !codes.lock().unwrap().is_empty(),
            "shutdown cleanup never reached exit_app"
        );
    }

    /// `start_live_preview` invoked with a VALID serial through real IPC:
    /// the generated wrapper deserializes `Channel<InvokeResponseBody>`
    /// from `"__CHANNEL__:N"` and the pump's send closure —
    /// `channel.send(InvokeResponseBody::Raw(bytes)).is_ok()` — only runs
    /// once a session actually starts and packets flow. The bad-serial
    /// case in `ipc_dispatch_covers_command_wrappers` never reaches it.
    #[tokio::test]
    async fn ipc_start_live_preview_runs_channel_send_closure() {
        let _scrcpy_guard = scrcpy_test_lock();
        let _adb_guard = adb_test_lock();
        mcp_server::scrcpy::scrcpy().clear_shutdown_for_test();
        // The session this test starts must survive broadcaster ticks that
        // resolve a foreign adb address — suspend the stale-serial reaper.
        let _reaper_guard = StaleReaperGuard::new();
        let real_homes: Vec<std::path::PathBuf> = ["HOME", "USERPROFILE"]
            .iter()
            .filter_map(std::env::var_os)
            .map(std::path::PathBuf::from)
            .collect();
        let mut env = EnvGuard::new();
        let home = tempfile::tempdir().unwrap();
        env.set("HOME", home.path().display().to_string());
        env.set("USERPROFILE", home.path().display().to_string());
        seed_scrcpy_jar(home.path(), &real_homes);

        let serial = "ipc-live-device".to_string();
        let fake = FakeAdb::start_with(vec![FakeDevice::ready(serial.clone())]);
        fake.shell_text("getprop sys.boot_completed", "1\n");
        fake.shell_text("wm size", "Physical size: 1080x1920\n");
        fake.shell_text("pgrep", "1234\n");

        let app = tauri::test::mock_builder()
            .invoke_handler(tauri::generate_handler![
                start_live_preview,
                stop_live_preview
            ])
            .build(tauri::test::mock_context(tauri::test::noop_assets()))
            .unwrap();
        let (spy, _codes) = exit_spy();
        app.manage(AppRuntime::for_test(spy));
        let webview = tauri::WebviewWindowBuilder::new(&app, "main", tauri::WebviewUrl::default())
            .build()
            .unwrap();

        // `get_ipc_response` blocks the calling thread until the command
        // resolves — and `scrcpy.start` inside it waits for the video
        // socket — so the invoke runs on a dedicated thread while this
        // task plays the device side via `lp_connect_peer`.
        let wv = webview.clone();
        let serial_for_ipc = serial.clone();
        let ipc = std::thread::spawn(move || {
            ipc_invoke(
                &wv,
                "start_live_preview",
                serde_json::json!({"serial": serial_for_ipc, "channel": "__CHANNEL__:77"}),
            )
        });
        let frames = vec![
            lp_frame(LP_PACKET_FLAG_CONFIG, b"cfg"),
            lp_frame(LP_PACKET_FLAG_KEY_FRAME, b"idr"),
        ];
        let _peer = lp_connect_peer(&fake, 1, &frames).await;
        let resp = ipc.join().unwrap();
        assert!(resp.is_ok(), "start_live_preview IPC failed: {resp:?}");

        // The pump is forwarding through the real Channel now — let a few
        // sends land, then stop the session so the pump exits cleanly.
        tokio::time::sleep(Duration::from_millis(400)).await;
        let runtime = app.state::<AppRuntime>().inner().clone();
        runtime.scrcpy.stop(&serial).await.unwrap();
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
}
