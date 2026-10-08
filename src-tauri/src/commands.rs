use mcp_server::adb::AdbManager;
use mcp_server::app_event::{AppEvent, ImageInstallKind};
use mcp_server::diagnostics::{AdbRuntime, Diagnostics, Snapshot};
use mcp_server::emulator::{self, EmulatorCache};
use mcp_server::scrcpy::ScrcpySessionManager;
use mcp_server::setup;
use mcp_server::tools::registry::ToolRegistry;
use serde::Deserialize;
use serde::Serialize;
use std::sync::Arc;
use tauri::{
    State,
    ipc::{Channel, InvokeResponseBody},
};
use tauri_plugin_updater::UpdaterExt;
use tokio::sync::Mutex;
use tokio_util::sync::CancellationToken;

/// Handle for the running MCP TCP listener: its lifecycle state plus the
/// task's join handle so shutdown can await a clean exit.
pub struct McpHost {
    pub lifecycle: mcp_server::DaemonLifecycle,
    task: tauri::async_runtime::JoinHandle<()>,
}

#[derive(Clone)]
pub struct AppRuntime {
    pub diagnostics: Arc<Diagnostics>,
    pub registry: Arc<ToolRegistry>,
    mcp_host: Arc<Mutex<Option<McpHost>>>,
    pub emulators: EmulatorCache,
    #[allow(dead_code)]
    pub scrcpy: &'static ScrcpySessionManager,
    #[allow(dead_code)]
    pub app_handle: tauri::AppHandle,
    shutting_down: Arc<std::sync::atomic::AtomicBool>,
    /// Cancellation token shared by all long-running background tasks
    /// (snapshot broadcaster, log consumer, emulator broadcaster, MCP
    /// listener, UI event forwarders). `request_shutdown()` cancels it.
    cancel: CancellationToken,
    event_tasks: Arc<Mutex<Vec<tauri::async_runtime::JoinHandle<()>>>>,
}

impl AppRuntime {
    pub fn new(app_handle: tauri::AppHandle) -> Self {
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
        let diag_for_broadcaster = diagnostics.clone();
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

    pub fn is_shutting_down(&self) -> bool {
        self.shutting_down
            .load(std::sync::atomic::Ordering::Acquire)
    }

    /// Mark the runtime as shutting down and cancel all background tasks.
    /// Returns `true` if this is the first caller to request shutdown.
    pub fn request_shutdown(&self) -> bool {
        let first = !self
            .shutting_down
            .swap(true, std::sync::atomic::Ordering::AcqRel);
        if first {
            self.cancel.cancel();
        }
        first
    }

    /// Clone the cancellation token for use in spawned tasks.
    pub fn cancellation_token(&self) -> CancellationToken {
        self.cancel.clone()
    }

    pub async fn stop_event_tasks(&self) {
        let mut tasks = self.event_tasks.lock().await;
        for task in tasks.drain(..) {
            task.abort();
        }
    }

    /// Stop all active scrcpy live-preview sessions. Called during shutdown
    /// to close ADB reverse tunnels and the on-device scrcpy server processes
    /// started by this application. Does NOT kill the global ADB server.
    pub async fn stop_scrcpy_sessions(&self) {
        self.scrcpy.stop_all().await;
    }

    /// Stop every per-device UiAutomator2 server: force-stops the on-device
    /// instrumentation and releases the `adb forward` rules. Best-effort —
    /// called during shutdown next to [`stop_scrcpy_sessions`].
    pub async fn stop_uiautomator_servers(&self) {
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
    pub async fn start_mcp_host(&self) {
        start_mcp_host_inner(&self.mcp_host, &self.registry, &self.diagnostics).await;
    }

    /// Stop the MCP TCP listener: request shutdown on its lifecycle (which
    /// cancels the listener's `CancellationToken` so the accept loop exits
    /// immediately) and await the task with a 5s timeout. No-op when the
    /// host is not running.
    pub async fn stop_mcp_host(&self) {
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
    let registry = registry.clone();
    let diagnostics = diagnostics.clone();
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
pub enum UiEvent {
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
pub struct ToolSummary {
    pub name: String,
    pub description: String,
}

#[tauri::command]
pub async fn get_bootstrap(state: State<'_, AppRuntime>) -> Result<serde_json::Value, String> {
    if state.is_shutting_down() {
        return Err("Application is shutting down".to_string());
    }
    Ok(state.diagnostics.build_bootstrap_payload().await)
}

#[tauri::command]
pub async fn get_snapshot(state: State<'_, AppRuntime>) -> Result<Snapshot, String> {
    if state.is_shutting_down() {
        return Err("Application is shutting down".to_string());
    }
    Ok(state.diagnostics.build_snapshot().await)
}

#[tauri::command]
pub async fn get_adb_runtime(state: State<'_, AppRuntime>) -> Result<AdbRuntime, String> {
    if state.is_shutting_down() {
        return Err("Application is shutting down".to_string());
    }
    Ok(state.diagnostics.build_adb_runtime().await)
}

#[tauri::command]
pub async fn list_tools(state: State<'_, AppRuntime>) -> Result<Vec<ToolSummary>, String> {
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
pub async fn subscribe_ui_events(
    state: State<'_, AppRuntime>,
    channel: Channel<UiEvent>,
) -> Result<(), String> {
    subscribe_ui_events_inner(&state, move |event| channel.send(event).is_ok()).await
}

/// Transport-neutral implementation of `subscribe_ui_events`: the `send`
/// closure delivers each `UiEvent` to the caller's transport (Tauri IPC
/// channel, or the non-Windows e2e TCP bridge). Returns `false` from `send`
/// to signal a disconnected client, which ends the forward loop.
pub async fn subscribe_ui_events_inner(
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
    let diagnostics = state.diagnostics.clone();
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
pub async fn request_app_shutdown(
    app: tauri::AppHandle,
    state: State<'_, AppRuntime>,
) -> Result<(), String> {
    let _ = app;
    request_app_shutdown_inner(&state).await
}

/// Transport-neutral implementation of `request_app_shutdown` — resolves the
/// `AppHandle` from the runtime so the e2e bridge can call it without Tauri
/// command context.
pub async fn request_app_shutdown_inner(state: &AppRuntime) -> Result<(), String> {
    if state.request_shutdown() {
        state.stop_event_tasks().await;
        let runtime = state.clone();
        let app_handle = state.app_handle.clone();
        tauri::async_runtime::spawn(async move {
            // Stop all active scrcpy sessions (closes ADB reverse tunnels).
            runtime.stop_scrcpy_sessions().await;
            // Stop per-device UiAutomator2 servers (force-stop the
            // instrumentation, release `adb forward` rules).
            runtime.stop_uiautomator_servers().await;
            // Stop the MCP listener (cancels its accept loop via the
            // lifecycle's CancellationToken and awaits task exit).
            runtime.stop_mcp_host().await;
            mcp_server::daemon::remove_discovery_file();
            log::info!("[APP] shutdown requested from UI → exiting");
            app_handle.exit(0);
        });
    }
    Ok(())
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UiRequest {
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
pub fn is_valid_serial(serial: &str) -> bool {
    serial
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.' || c == ':' || c == '_')
}

#[tauri::command]
pub async fn ui_command(
    state: State<'_, AppRuntime>,
    request: UiRequest,
) -> Result<serde_json::Value, String> {
    ui_command_inner(&state, request).await
}

/// Transport-neutral implementation of `ui_command` — callable both from the
/// Tauri invoke handler and from the non-Windows e2e TCP bridge.
#[allow(
    clippy::too_many_lines,
    clippy::implicit_clone,
    clippy::redundant_clone
)]
pub async fn ui_command_inner(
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
            let diagnostics = state.diagnostics.clone();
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
            let diagnostics = state.diagnostics.clone();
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
pub async fn start_live_preview(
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
pub async fn start_live_preview_inner(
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
    // Start (or reuse) the scrcpy session.
    log::debug!("[start_live_preview] calling scrcpy.start for serial={serial:?}");
    state.scrcpy.start(serial).await?;
    log::debug!("[start_live_preview] scrcpy.start returned for serial={serial:?}");
    state.diagnostics.sync_scrcpy_status().await;
    let session = state
        .scrcpy
        .get(serial)
        .await
        .ok_or_else(|| "Scrcpy session not found after start".to_string())?;
    let info = LivePreviewInfo {
        width: session.video_width,
        height: session.video_height,
    };
    log::info!(
        "[start_live_preview] session ready for {serial:?}: {}x{}, subscribing to video stream",
        info.width,
        info.height
    );
    let (mut rx, cached_config) = session.subscribe_video();
    let serial_for_stop = serial.to_string();
    let scrcpy = state.scrcpy;
    let diagnostics = state.diagnostics.clone();
    let task = tauri::async_runtime::spawn(async move {
        let mut frame_count: u64 = 0;
        // A late subscriber doesn't get the codec-config packet that was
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
            log::debug!("[start_live_preview] stopping scrcpy session for {serial_for_stop:?}");
            let _ = scrcpy.stop(&serial_for_stop).await;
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
                recv = rx.recv() => match recv {
                    Ok(packet) => {
                        frame_count += 1;
                        if frame_count <= 5 || frame_count.is_multiple_of(100) {
                            log::debug!(
                                "[start_live_preview] forwarding frame #{frame_count} for {serial_for_stop:?} ({} bytes)",
                                packet.data.len()
                            );
                        }
                        if !send(Vec::from(packet.data)) {
                            log::info!("[start_live_preview] frontend channel closed for {serial_for_stop:?} after {frame_count} frames");
                            break;
                        }
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(n)) => {
                        log::warn!("[start_live_preview] lagged {n} frames for {serial_for_stop:?}");
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => {
                        log::info!("[start_live_preview] video broadcast closed for {serial_for_stop:?} after {frame_count} frames");
                        break;
                    }
                }
            }
        }
        // Stop the session when the channel closes or cancellation fires.
        log::debug!("[start_live_preview] stopping scrcpy session for {serial_for_stop:?}");
        let _ = scrcpy.stop(&serial_for_stop).await;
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

/// Stop the live preview session for the given serial. Safe to call when no
/// session is active (no-op).
#[tauri::command]
pub async fn stop_live_preview(state: State<'_, AppRuntime>, serial: String) -> Result<(), String> {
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
pub async fn inject_touch(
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
pub async fn inject_back(state: State<'_, AppRuntime>, serial: String) -> Result<(), String> {
    if !is_valid_serial(&serial) {
        return Err("Invalid serial format".to_string());
    }
    state.scrcpy.inject_back(&serial).await
}

/// Send a "home" key event to the active scrcpy session.
#[tauri::command]
pub async fn inject_home(state: State<'_, AppRuntime>, serial: String) -> Result<(), String> {
    if !is_valid_serial(&serial) {
        return Err("Invalid serial format".to_string());
    }
    state.scrcpy.inject_home(&serial).await
}

/// Send a "recent apps" key event to the active scrcpy session.
#[tauri::command]
pub async fn inject_app_switch(state: State<'_, AppRuntime>, serial: String) -> Result<(), String> {
    if !is_valid_serial(&serial) {
        return Err("Invalid serial format".to_string());
    }
    state.scrcpy.inject_app_switch(&serial).await
}

/// Send a "power" key event to the active scrcpy session (toggles screen).
#[tauri::command]
pub async fn inject_power(state: State<'_, AppRuntime>, serial: String) -> Result<(), String> {
    if !is_valid_serial(&serial) {
        return Err("Invalid serial format".to_string());
    }
    state.scrcpy.inject_power(&serial).await
}

/// Send a "volume up" key event to the active scrcpy session.
#[tauri::command]
pub async fn inject_volume_up(state: State<'_, AppRuntime>, serial: String) -> Result<(), String> {
    if !is_valid_serial(&serial) {
        return Err("Invalid serial format".to_string());
    }
    state.scrcpy.inject_volume_up(&serial).await
}

/// Send a "volume down" key event to the active scrcpy session.
#[tauri::command]
pub async fn inject_volume_down(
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
pub async fn inject_screenshot(state: State<'_, AppRuntime>, serial: String) -> Result<(), String> {
    if !is_valid_serial(&serial) {
        return Err("Invalid serial format".to_string());
    }
    state.scrcpy.inject_screenshot(&serial).await
}

/// Rotate the device screen via the active scrcpy session.
#[tauri::command]
pub async fn rotate_device(state: State<'_, AppRuntime>, serial: String) -> Result<(), String> {
    if !is_valid_serial(&serial) {
        return Err("Invalid serial format".to_string());
    }
    state.scrcpy.rotate_device(&serial).await
}

/// Turn the device screen on via the active scrcpy session.
#[tauri::command]
pub async fn screen_on(state: State<'_, AppRuntime>, serial: String) -> Result<(), String> {
    if !is_valid_serial(&serial) {
        return Err("Invalid serial format".to_string());
    }
    state.scrcpy.screen_on(&serial).await
}

/// Turn the device screen off via the active scrcpy session.
#[tauri::command]
pub async fn screen_off(state: State<'_, AppRuntime>, serial: String) -> Result<(), String> {
    if !is_valid_serial(&serial) {
        return Err("Invalid serial format".to_string());
    }
    state.scrcpy.screen_off(&serial).await
}

/// Metadata returned by `start_live_preview` — the device's video resolution,
/// needed by the frontend to configure the WebCodecs decoder.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LivePreviewInfo {
    pub width: u32,
    pub height: u32,
}

/// Touch input for `inject_touch`. The frontend sends normalized (0..1)
/// coordinates; the scrcpy protocol encodes them as fixed-point integers.
#[derive(Clone, Debug, Deserialize)]
pub struct TouchInput {
    pub action: String,
    pub x: f32,
    pub y: f32,
}

// ---------------------------------------------------------------------------
// Auto-update (tauri-plugin-updater)
// ---------------------------------------------------------------------------

/// Result of `check_for_updates`. `available=false` means the app is up to
/// date; otherwise `version` + `published_at` + `body` describe the newest
/// release found on GitHub Releases.
#[derive(Clone, Serialize)]
pub struct UpdateInfo {
    pub available: bool,
    pub version: String,
    pub published_at: String,
    pub body: String,
}

/// Check GitHub Releases for a newer version of the app.
///
/// Uses `tauri-plugin-updater` which reads the `plugins.updater` section of
/// `tauri.conf.json` (endpoints + pubkey). Returns `available=false` when the
/// current version matches the latest release **or** when the endpoint is
/// unreachable (e.g. no releases published yet, network error). This keeps
/// the update check non-fatal — the user can retry manually.
#[tauri::command]
pub async fn check_for_updates(app: tauri::AppHandle) -> Result<UpdateInfo, String> {
    log::trace!("[cmd::check_for_updates] called");
    let updater = app.updater().map_err(|e| {
        log::error!("[cmd::check_for_updates] failed: updater plugin not available: {e}");
        format!("updater plugin not available: {e}")
    })?;
    match updater.check().await {
        Ok(Some(update)) => {
            log::info!(
                "[cmd::check_for_updates] update available: v{}",
                update.version
            );
            Ok(UpdateInfo {
                available: true,
                version: update.version.clone(),
                published_at: update.date.map_or_else(String::new, |d| d.to_string()),
                body: update.body.unwrap_or_default(),
            })
        }
        Ok(None) => {
            log::debug!("[cmd::check_for_updates] result: up to date (no update available)");
            Ok(UpdateInfo {
                available: false,
                version: String::new(),
                published_at: String::new(),
                body: String::new(),
            })
        }
        Err(e) => {
            // Non-fatal: endpoint may be unreachable (no releases yet, network
            // issue, 404, etc.). Log and return "up to date" so the UI doesn't
            // show an error on every mount.
            log::warn!("Update check failed (treating as up-to-date): {e}");
            Ok(UpdateInfo {
                available: false,
                version: String::new(),
                published_at: String::new(),
                body: String::new(),
            })
        }
    }
}

/// Download and install the latest update (if any). The app exits after the
/// installer completes — the user is prompted to restart via the UI before
/// calling this command.
#[tauri::command]
pub async fn install_update(app: tauri::AppHandle) -> Result<(), String> {
    log::trace!("[cmd::install_update] called");
    let updater = app.updater().map_err(|e| {
        log::error!("[cmd::install_update] failed: updater plugin not available: {e}");
        format!("updater plugin not available: {e}")
    })?;
    let update = updater.check().await.map_err(|e| {
        log::error!("[cmd::install_update] failed to check for updates: {e}");
        format!("failed to check for updates: {e}")
    })?;
    let update = update.ok_or_else(|| {
        log::error!("[cmd::install_update] failed: no update available");
        "no update available".to_string()
    })?;
    log::info!(
        "[cmd::install_update] downloading and installing update v{}",
        update.version
    );
    update
        .download_and_install(|_chunk_len, _total| {}, || {})
        .await
        .map_err(|e| {
            log::error!("[cmd::install_update] failed to install update: {e}");
            format!("failed to install update: {e}")
        })?;
    log::info!("[cmd::install_update] result: update installed successfully");
    Ok(())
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
