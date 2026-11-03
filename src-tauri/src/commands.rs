use mcp_server::adb::AdbManager;
use mcp_server::app_event::{AppEvent, ImageInstallKind};
use mcp_server::diagnostics::{AdbRuntime, Diagnostics, Snapshot};
use mcp_server::emulator::{self, EmulatorCache};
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
    pub app_handle: tauri::AppHandle,
    shutting_down: Arc<std::sync::atomic::AtomicBool>,
    /// Cancellation token shared by all long-running background tasks
    /// (snapshot broadcaster, log consumer, emulator broadcaster, MCP
    /// listener, UI event forwarders). `request_shutdown()` cancels it.
    cancel: CancellationToken,
    event_tasks: Arc<Mutex<Vec<tauri::async_runtime::JoinHandle<()>>>>,
}

impl AppRuntime {
    pub(crate) fn new(app_handle: tauri::AppHandle) -> Self {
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
        let diag_for_broadcaster = Arc::clone(&diagnostics);
        let emulators_for_broadcaster = emulators.clone();
        tauri::async_runtime::spawn(async move {
            diag_for_broadcaster.start_broadcaster();
            emulator::spawn_emulator_broadcaster(
                (*diag_for_broadcaster).clone(),
                emulators_for_broadcaster,
            );
        });

        Self {
            diagnostics,
            registry,
            mcp_host: Arc::new(Mutex::new(None)),
            emulators,
            scrcpy: mcp_server::scrcpy::scrcpy(),
            app_handle,
            shutting_down: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            cancel,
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
        if let Err(error) = mcp_server::daemon::run_mcp_tcp_listener(
            registry,
            diagnostics,
            listener_lifecycle,
            None,
            Some(auth),
        )
        .await
        {
            log::error!("[MCP] listener stopped: {error:#}");
        }
        log::trace!("[app::start_mcp_host] listener task exited");
    });
    *guard = Some(McpHost { lifecycle, task });
    true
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
        snapshot: Snapshot,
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
    let mut payload = state.diagnostics.build_bootstrap_payload().await;
    if let Some(obj) = payload.as_object_mut() {
        // The header only offers "Uninstall" for installed builds — a dev
        // run has no uninstaller exe next to the app binary.
        obj.insert(
            "uninstallerAvailable".to_string(),
            crate::uninstaller_path().is_some().into(),
        );
    }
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
    subscribe_ui_events_inner(&state, move |event| channel.send(event).is_ok()).await
}

/// Transport-neutral implementation of `subscribe_ui_events`: the `send`
/// closure delivers each `UiEvent` to the caller's transport (Tauri IPC
/// channel, or the non-Windows e2e TCP bridge). Returns `false` from `send`
/// to signal a disconnected client, which ends the forward loop.
pub(crate) async fn subscribe_ui_events_inner(
    state: &AppRuntime,
    send: impl Fn(UiEvent) -> bool + Send + 'static,
) -> Result<(), String> {
    if state.is_shutting_down() {
        return Err("Application is shutting down".to_string());
    }
    // Subscribe to the transport-neutral event bus before sending the initial
    // snapshot so we don't miss any changes between the bootstrap fetch and
    // the subscription.
    let mut rx = state.diagnostics.subscribe();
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
        snapshot: snap,
    });
    let adb = diagnostics.build_adb_runtime().await;
    let _ = send(UiEvent::AdbRuntime {
        revision: base_revision,
        runtime: adb,
    });

    let task = tauri::async_runtime::spawn(async move {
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
                            snapshot: snap,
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
    });
    state.event_tasks.lock().await.push(task);
    Ok(())
}

#[tauri::command]
pub(crate) async fn request_app_shutdown(
    app: tauri::AppHandle,
    state: State<'_, AppRuntime>,
) -> Result<(), String> {
    let _ = app;
    request_app_shutdown_inner(&state).await
}

/// Launches the bundled uninstaller (`Uninstall Android UI MCP Server.exe
/// --uninstall`) and quits — the uninstaller takes over removal while the
/// app's own shutdown releases file handles. The frontend calls this from
/// the header's "Uninstall" button after user confirmation.
#[tauri::command]
pub(crate) fn uninstall_app(app: tauri::AppHandle) -> Result<(), String> {
    if crate::uninstaller_path().is_none() {
        return Err("Uninstaller not found next to the application executable.".to_string());
    }
    crate::run_uninstaller(&app);
    Ok(())
}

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

pub(crate) async fn request_app_shutdown_inner(state: &AppRuntime) -> Result<(), String> {
    if state.request_shutdown() {
        log::info!("[APP] shutdown requested — stopping sessions and listener");
        state.stop_event_tasks().await;
        let runtime = state.clone();
        let app_handle = state.app_handle.clone();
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
            match tokio::time::timeout(SHUTDOWN_GRACE, cleanup).await {
                Ok(()) => log::info!("[APP] shutdown cleanup finished"),
                Err(_) => {
                    log::warn!("[APP] shutdown cleanup exceeded {SHUTDOWN_GRACE:?} — forcing exit");
                }
            }
            mcp_server::daemon::remove_discovery_file();
            log::info!("[APP] shutdown requested from UI → exiting");
            app_handle.exit(0);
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

/// ADB serials may contain alphanumerics plus `-`, `.`, `:`, `_` (e.g.
/// `emulator-5554`, `192.168.1.5:5555`). Shared by the live-preview commands
/// and the non-Windows e2e bridge.
pub(crate) fn is_valid_serial(serial: &str) -> bool {
    serial
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.' || c == ':' || c == '_')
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
    clippy::implicit_clone,
    clippy::redundant_clone,
    reason = "single linear dispatch over 80+ tools; explicit Arc clones keep shared-state ownership visible"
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
            emulator::start_avd(&name)
                .await
                .map_err(|error| error.to_string())?;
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
            emulator::stop_avd(&serial)
                .await
                .map_err(|error| error.to_string())?;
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
            emulator::rename_avd(&name, &new_name)
                .await
                .map_err(|error| error.to_string())?;
            if state.emulators.refresh().await {
                state.emulators.broadcast(&state.diagnostics).await;
            }
            Ok(serde_json::json!({ "success": true }))
        }
        "emulators.delete" => {
            let name = text(&payload, "name")?;
            emulator::delete_avd(&name)
                .await
                .map_err(|error| error.to_string())?;
            if state.emulators.refresh().await {
                state.emulators.broadcast(&state.diagnostics).await;
            }
            Ok(serde_json::json!({ "success": true }))
        }
        "emulators.images" => Ok(serde_json::json!({
            "success": true,
            "images": emulator::list_system_images().await.map_err(|error| error.to_string())?,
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
            let profiles = emulator::list_device_profiles()
                .await
                .map_err(|error| error.to_string())?;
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
            emulator::create_avd(&name, package, device)
                .await
                .map_err(|error| error.to_string())?;
            if state.emulators.refresh().await {
                state.emulators.broadcast(&state.diagnostics).await;
            }
            Ok(serde_json::json!({ "success": true }))
        }
        "setup.detect" => {
            Ok(serde_json::to_value(setup::detect_clients()).map_err(|error| error.to_string())?)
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
                .unwrap_or("android-mcp-server")
                .to_owned();
            let server_name = payload
                .get("name")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("android-ui-mcp-server")
                .to_owned();
            let result = tokio::task::spawn_blocking(move || {
                setup::apply_setup(&ids, &server_command, &server_name)
            })
            .await
            .map_err(|error| error.to_string())?;
            serde_json::to_value(result).map_err(|error| error.to_string())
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
                |content| serde_json::to_value(content).map_err(|error| error.to_string()),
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
            crate::embedded::readme(locale).map_or_else(
                || Err("README not found".to_string()),
                |content| {
                    // Strip the language navigation block — it's only useful in
                    // the raw Markdown files on disk, not in the rendered UI.
                    let stripped = strip_lang_nav(content);
                    serde_json::to_value(stripped).map_err(|error| error.to_string())
                },
            )
        }
        "wizard.transport" => {
            let transport = payload
                .get("transport")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("wifi");
            state
                .diagnostics
                .set_transport(Some(transport.to_string()))
                .await;
            if transport == "usb" {
                state.diagnostics.set_phase("waiting-manual-fallback").await;
            } else {
                state.diagnostics.set_phase("waiting-pairing-method").await;
            }
            Ok(serde_json::json!({ "success": true, "transport": transport }))
        }
        "wizard.pairing_method" => {
            let method = payload
                .get("method")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("manual");
            state
                .diagnostics
                .set_pairing_method(Some(method.to_string()))
                .await;
            state
                .diagnostics
                .set_phase(if method == "qr" {
                    "discovering-pairing-endpoint"
                } else {
                    "pairing"
                })
                .await;
            Ok(serde_json::json!({ "success": true, "method": method }))
        }
        "wizard.usb_connect" => {
            state.diagnostics.set_phase("connecting").await;
            let result = tokio::task::spawn_blocking(|| {
                AdbManager::new().map(|manager| manager.reconnect_offline())
            })
            .await
            .map_err(|error| error.to_string())?
            .map_err(|error| error.to_string())?;
            if !result.success {
                return Err(result
                    .error
                    .unwrap_or_else(|| "USB connect failed".to_string()));
            }
            state.diagnostics.set_phase("finished").await;
            Ok(serde_json::json!({ "success": true }))
        }
        "wizard.connect" => {
            let host = text(&payload, "connectIp")?;
            let port = payload
                .get("connectPort")
                .and_then(serde_json::Value::as_u64)
                .and_then(|value| u16::try_from(value).ok())
                .ok_or("connectPort is required")?;
            let result = tokio::task::spawn_blocking(move || {
                AdbManager::new().map(|manager| manager.remote_connect(&host, port))
            })
            .await
            .map_err(|error| error.to_string())?
            .map_err(|error| error.to_string())?;
            if !result.success {
                return Err(result.error.unwrap_or_else(|| "connect failed".to_string()));
            }
            state.diagnostics.set_phase("finished").await;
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
            let result = tokio::task::spawn_blocking(move || {
                AdbManager::new().map(|manager| manager.pair(&host, port, &code))
            })
            .await
            .map_err(|error| error.to_string())?
            .map_err(|error| error.to_string())?;
            if !result.success {
                return Err(result.error.unwrap_or_else(|| "pair failed".to_string()));
            }
            state
                .diagnostics
                .set_phase("waiting-connect-endpoint")
                .await;
            Ok(serde_json::json!({ "success": true }))
        }
        "wizard.reset" => {
            state.diagnostics.set_phase("init").await;
            state.diagnostics.set_pairing_method(None).await;
            Ok(serde_json::json!({ "success": true }))
        }
        "control.stop" => {
            let manager = AdbManager::new()?;
            let result = manager.kill_server();
            if !result.success {
                return Err(result
                    .error
                    .unwrap_or_else(|| "Failed to stop ADB server".to_string()));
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
                    .unwrap_or_else(|| "Failed to restart ADB server".to_string()));
            }
            Ok(
                serde_json::json!({ "success": true, "message": "ADB server restarted", "details": result.output.unwrap_or_default() }),
            )
        }
        "control.log.clear" => {
            state.diagnostics.clear_logs().await;
            Ok(serde_json::json!({ "success": true }))
        }
        "agent.disconnect" | "control.agent.disconnect" => {
            let id = text(&payload, "id")?;
            state.diagnostics.remove_ai_agent(&id).await;
            Ok(serde_json::json!({ "success": true }))
        }
        "control.session.disconnect" | "control.session.kill" => {
            let id = text(&payload, "id")?;
            if let Some((host, port)) = id.rsplit_once(':') {
                let port = port.parse::<u16>().map_err(|_| "Invalid endpoint port")?;
                let _ = AdbManager::new()?.remote_disconnect(host, port);
            }
            state.diagnostics.log(format!("Session disconnected: {id}"));
            Ok(serde_json::json!({ "success": true }))
        }
        "control.session.reconnect" => {
            let id = text(&payload, "id")?;
            if let Some((host, port)) = id.rsplit_once(':') {
                let port = port.parse::<u16>().map_err(|_| "Invalid endpoint port")?;
                let _ = AdbManager::new()?.remote_connect(host, port);
            } else {
                let _ = AdbManager::new()?.reconnect_offline();
            }
            state.diagnostics.clear_manual_disconnect(&id).await;
            Ok(serde_json::json!({ "success": true }))
        }
        "control.session.kill_no_reconnect" => {
            let id = text(&payload, "id")?;
            state.diagnostics.mark_manual_disconnect(&id).await;
            if let Some((host, port)) = id.rsplit_once(':') {
                let port = port.parse::<u16>().map_err(|_| "Invalid endpoint port")?;
                let _ = AdbManager::new()?.remote_disconnect(host, port);
            }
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
                return Err(result.error.unwrap_or_else(|| "connect failed".to_string()));
            }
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
    start_live_preview_inner(&state, &serial, move |bytes| {
        channel.send(InvokeResponseBody::Raw(bytes)).is_ok()
    })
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
pub(crate) async fn start_live_preview_inner(
    state: &AppRuntime,
    serial: &str,
    send: impl Fn(Vec<u8>) -> bool + Send + 'static,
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
                        log::warn!("[start_live_preview] lagged {n} frames for {serial_for_stop:?}");
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => {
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
                            log::info!("[start_live_preview] video broadcast closed for {serial_for_stop:?} after {frame_count} frames");
                            break;
                        }
                    }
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
    let deadline = tokio::time::Instant::now() + SESSION_RESTART_WINDOW;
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
    use super::*;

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
                snapshot: Snapshot::default(),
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
        ];
        for (i, app_event) in cases.into_iter().enumerate() {
            let ui_event = UiEvent::from_app_event(app_event);
            // Verify the mapping produced a valid serializable event.
            let json = serde_json::to_string(&ui_event)
                .unwrap_or_else(|e| panic!("variant {i} failed to serialize: {e}"));
            assert!(
                json.contains("\"type\":"),
                "variant {i} missing type tag: {json}"
            );
        }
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
}
