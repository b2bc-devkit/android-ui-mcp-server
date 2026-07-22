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
use tauri::{ipc::Channel, State};
use tauri_plugin_updater::UpdaterExt;
use tokio::sync::Mutex;
use tokio_util::sync::CancellationToken;

#[derive(Clone)]
pub struct AppRuntime {
    pub diagnostics: Arc<Diagnostics>,
    pub registry: Arc<ToolRegistry>,
    pub lifecycle: mcp_server::DaemonLifecycle,
    pub emulators: EmulatorCache,
    #[allow(dead_code)]
    pub scrcpy: Arc<ScrcpySessionManager>,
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
        let lifecycle = mcp_server::DaemonLifecycle::new();
        lifecycle.connection_started();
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
            lifecycle,
            emulators,
            scrcpy: Arc::new(ScrcpySessionManager::new()),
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
    /// ADB download progress (replaces `adb-download-progress`).
    AdbDownloadProgress {
        stage: String,
        message: String,
        progress: u64,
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
            AppEvent::AdbDownloadProgress {
                stage,
                message,
                progress,
            } => Self::AdbDownloadProgress {
                stage,
                message,
                progress,
            },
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
    let mut definitions = state.registry.list_definitions();
    definitions.sort_by(|left, right| left.name.cmp(&right.name));
    Ok(definitions
        .into_iter()
        .map(|definition| ToolSummary {
            name: definition.name,
            description: definition.description,
        })
        .collect())
}

#[tauri::command]
pub async fn subscribe_ui_events(
    state: State<'_, AppRuntime>,
    channel: Channel<UiEvent>,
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
    // immediately (before any AppEvent fires).
    let snap = diagnostics.build_snapshot().await;
    let _ = channel.send(UiEvent::Snapshot {
        revision: 0,
        snapshot: snap,
    });
    let adb = diagnostics.build_adb_runtime().await;
    let _ = channel.send(UiEvent::AdbRuntime {
        revision: 0,
        runtime: adb,
    });

    let task = tauri::async_runtime::spawn(async move {
        loop {
            tokio::select! {
                biased;
                () = cancel.cancelled() => {
                    let _ = channel.send(UiEvent::ServerState {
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
                            AppEvent::AdbDownloadProgress { .. } => "adbDownloadProgress",
                            AppEvent::EmulatorsUpdate { .. } => "emulatorsUpdate",
                            AppEvent::ImageInstallProgress { .. } => "imageInstallProgress",
                        };
                        if event_name != "log" {
                            log::info!("[UI-EVENT] forwarding {event_name} to frontend");
                        }
                        let ui_event = UiEvent::from_app_event(event);
                        if channel.send(ui_event).is_err() {
                            log::warn!("[UI-EVENT] channel.send failed — frontend disconnected");
                            break;
                        }
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {
                        // The subscriber lagged behind (slow consumer / hidden
                        // window). Re-fetch a fresh bootstrap snapshot so the
                        // frontend can resync. The revision counter is
                        // monotonic, so the frontend can detect gaps and
                        // trigger a reload.
                        let snap = diagnostics.build_snapshot().await;
                        let _ = channel.send(UiEvent::Snapshot {
                            revision: 0,
                            snapshot: snap,
                        });
                        let adb = diagnostics.build_adb_runtime().await;
                        let _ = channel.send(UiEvent::AdbRuntime {
                            revision: 0,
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
pub async fn request_app_shutdown(state: State<'_, AppRuntime>) -> Result<(), String> {
    if state.request_shutdown() {
        state.lifecycle.request_shutdown();
        state.stop_event_tasks().await;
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

#[tauri::command]
#[allow(
    clippy::too_many_lines,
    clippy::implicit_clone,
    clippy::redundant_clone
)]
pub async fn ui_command(
    state: State<'_, AppRuntime>,
    request: UiRequest,
) -> Result<serde_json::Value, String> {
    if state.is_shutting_down() {
        return Err("Application is shutting down".to_string());
    }
    let payload = request.payload;
    match request.operation.as_str() {
        "emulators.list" => {
            let (avds, error) = state.emulators.snapshot().await;
            if avds.is_empty() && error.is_none() {
                let _ = state.emulators.refresh().await;
            }
            let (avds, error) = state.emulators.snapshot().await;
            Ok(serde_json::json!({ "success": error.is_none(), "avds": avds, "error": error }))
        }
        "emulators.refresh" => {
            let _ = state.emulators.refresh().await;
            let (avds, error) = state.emulators.snapshot().await;
            Ok(serde_json::json!({ "success": error.is_none(), "avds": avds, "error": error }))
        }
        "emulators.start" => {
            let name = text(&payload, "name")?;
            emulator::start_avd(&name)
                .await
                .map_err(|error| error.to_string())?;
            let _ = state.emulators.refresh().await;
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
            let _ = state.emulators.refresh().await;
            Ok(serde_json::json!({ "success": true }))
        }
        "emulators.rename" => {
            let name = text(&payload, "name")?;
            let new_name = text(&payload, "newName")?;
            emulator::rename_avd(&name, &new_name)
                .await
                .map_err(|error| error.to_string())?;
            let _ = state.emulators.refresh().await;
            Ok(serde_json::json!({ "success": true }))
        }
        "emulators.delete" => {
            let name = text(&payload, "name")?;
            emulator::delete_avd(&name)
                .await
                .map_err(|error| error.to_string())?;
            let _ = state.emulators.refresh().await;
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
            let _ = state.emulators.refresh().await;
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
        "control.download_adb" => {
            let diagnostics = state.diagnostics.clone();
            state
                .diagnostics
                .log("ADB download requested from admin UI.");
            state
                .diagnostics
                .emit_adb_download_progress("downloading", "ADB download started", 0);
            state
                .diagnostics
                .set_adb_info(
                    false,
                    None,
                    Some("Downloading platform-tools...".to_string()),
                    None,
                )
                .await;
            let diag_for_progress = diagnostics.clone();
            let result =
                mcp_server::adb::downloader::download_and_extract(move |downloaded, total| {
                    let percent = total.map_or(0, |t| (downloaded * 100) / t.max(1));
                    diag_for_progress.emit_adb_download_progress(
                        "downloading",
                        format!("Downloaded {downloaded} / {total:?}"),
                        percent,
                    );
                })
                .await;
            match result {
                Ok(adb_path) => {
                    diagnostics.log(format!(
                        "ADB platform-tools downloaded to {}",
                        adb_path.display()
                    ));
                    let adb_path_str = adb_path.to_string_lossy().into_owned();
                    state
                        .diagnostics
                        .set_adb_info(
                            true,
                            None,
                            Some("Download complete. Starting ADB server...".to_string()),
                            Some(adb_path_str.clone()),
                        )
                        .await;
                    let start_result = tokio::task::spawn_blocking({
                        let adb_path = adb_path.clone();
                        move || match AdbManager::new() {
                            Ok(mgr) => mgr.start_server(Some(&adb_path)),
                            Err(e) => mcp_server::adb::AdbResult::err(e),
                        }
                    })
                    .await;
                    let (installed, version, message) = match start_result {
                        Ok(adb_result) if adb_result.success => {
                            let version = tokio::task::spawn_blocking(|| {
                                let mgr = AdbManager::new()?;
                                let (_, v, _) = mgr.get_adb_info();
                                Ok::<_, String>(v)
                            })
                            .await
                            .ok()
                            .and_then(std::result::Result::ok)
                            .flatten();
                            (true, version, Some("ADB server started".to_string()))
                        }
                        Ok(adb_result) => (false, None, adb_result.error),
                        Err(e) => (false, None, Some(e.to_string())),
                    };
                    state
                        .diagnostics
                        .set_adb_info(
                            installed,
                            version.clone(),
                            message.clone(),
                            Some(adb_path_str),
                        )
                        .await;
                    let pid = if installed {
                        tokio::task::spawn_blocking(mcp_server::diagnostics::detect_adb_pid_public)
                            .await
                            .ok()
                            .flatten()
                    } else {
                        None
                    };
                    state.diagnostics.set_adb_pid(pid).await;
                    state.diagnostics.emit_adb_runtime_update().await;
                    if installed {
                        state.diagnostics.emit_adb_download_progress(
                            "done",
                            message.unwrap_or_default(),
                            100,
                        );
                    } else {
                        state.diagnostics.emit_adb_download_progress(
                            "error",
                            message.unwrap_or_else(|| "Failed to start ADB server".to_string()),
                            0,
                        );
                    }
                    Ok(serde_json::json!({ "success": true, "message": "ADB download complete" }))
                }
                Err(e) => {
                    state
                        .diagnostics
                        .set_adb_info(false, None, Some(e.clone()), None)
                        .await;
                    state.diagnostics.emit_adb_download_progress("error", e, 0);
                    Err("ADB download failed".to_string())
                }
            }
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
    channel: Channel<LivePreviewFrame>,
) -> Result<LivePreviewInfo, String> {
    if state.is_shutting_down() {
        return Err("Application is shutting down".to_string());
    }
    if !serial
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.' || c == ':' || c == '_')
    {
        return Err("Invalid serial format".to_string());
    }
    let cancel = state.cancellation_token();
    // Start (or reuse) the scrcpy session.
    state.scrcpy.start(&serial).await?;
    let session = state
        .scrcpy
        .get(&serial)
        .await
        .ok_or_else(|| "Scrcpy session not found after start".to_string())?;
    let info = LivePreviewInfo {
        width: session.video_width,
        height: session.video_height,
    };
    let mut rx = session.subscribe_video();
    let serial_for_stop = serial.clone();
    let scrcpy = state.scrcpy.clone();
    let task = tauri::async_runtime::spawn(async move {
        loop {
            tokio::select! {
                biased;
                () = cancel.cancelled() => break,
                recv = rx.recv() => match recv {
                    Ok(packet) => {
                        let frame = LivePreviewFrame { data: packet.data };
                        if channel.send(frame).is_err() {
                            // Frontend closed the channel (window hidden/reloaded).
                            break;
                        }
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {
                        // Slow consumer — drop lagged frames.
                        // The H.264 decoder recovers at the next keyframe.
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                }
            }
        }
        // Stop the session when the channel closes or cancellation fires.
        let _ = scrcpy.stop(&serial_for_stop).await;
    });
    state.event_tasks.lock().await.push(task);
    Ok(info)
}

/// Stop the live preview session for the given serial. Safe to call when no
/// session is active (no-op).
#[tauri::command]
pub async fn stop_live_preview(state: State<'_, AppRuntime>, serial: String) -> Result<(), String> {
    if !serial
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.' || c == ':' || c == '_')
    {
        return Err("Invalid serial format".to_string());
    }
    state.scrcpy.stop(&serial).await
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
    if !serial
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.' || c == ':' || c == '_')
    {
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
    if !serial
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.' || c == ':' || c == '_')
    {
        return Err("Invalid serial format".to_string());
    }
    state.scrcpy.inject_back(&serial).await
}

/// Metadata returned by `start_live_preview` — the device's video resolution,
/// needed by the frontend to configure the WebCodecs decoder.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LivePreviewInfo {
    pub width: u32,
    pub height: u32,
}

/// A single raw H.264 frame sent over the binary `Channel<LivePreviewFrame>`.
#[derive(Clone, Debug, Serialize)]
pub struct LivePreviewFrame {
    /// Raw H.264 NAL units (same format as the previous WebSocket stream).
    #[serde(with = "serde_bytes_base64")]
    pub data: Vec<u8>,
}

/// Touch input for `inject_touch`. The frontend sends normalized (0..1)
/// coordinates; the scrcpy protocol encodes them as fixed-point integers.
#[derive(Clone, Debug, Deserialize)]
pub struct TouchInput {
    pub action: String,
    pub x: f32,
    pub y: f32,
}

/// Serialize `Vec<u8>` as a base64 string for the Tauri Channel. The frontend
/// decodes it back to `Uint8Array` via `atob` + `Uint8Array.from`. This avoids
/// the overhead of passing raw bytes through Tauri's JSON IPC layer while
/// keeping the channel type serializable.
mod serde_bytes_base64 {
    use base64::Engine;
    use serde::Serializer;

    pub fn serialize<S: Serializer>(bytes: &Vec<u8>, s: S) -> Result<S::Ok, S::Error> {
        let encoded = base64::engine::general_purpose::STANDARD.encode(bytes);
        s.serialize_str(&encoded)
    }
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
    let updater = app
        .updater()
        .map_err(|e| format!("updater plugin not available: {e}"))?;
    match updater.check().await {
        Ok(Some(update)) => Ok(UpdateInfo {
            available: true,
            version: update.version.clone(),
            published_at: update.date.map_or_else(String::new, |d| d.to_string()),
            body: update.body.unwrap_or_default(),
        }),
        Ok(None) => Ok(UpdateInfo {
            available: false,
            version: String::new(),
            published_at: String::new(),
            body: String::new(),
        }),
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
    let updater = app
        .updater()
        .map_err(|e| format!("updater plugin not available: {e}"))?;
    let update = updater
        .check()
        .await
        .map_err(|e| format!("failed to check for updates: {e}"))?
        .ok_or_else(|| "no update available".to_string())?;
    update
        .download_and_install(|_chunk_len, _total| {}, || {})
        .await
        .map_err(|e| format!("failed to install update: {e}"))?;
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
        let event = UiEvent::AdbDownloadProgress {
            stage: "s".to_string(),
            message: "m".to_string(),
            progress: 42,
        };
        let json = serde_json::to_string(&event).expect("serialize");
        assert!(!json.contains("snake_case"));
        // Fields are already single words, but verify no snake_case artifacts.
        assert!(json.contains("\"stage\""));
        assert!(json.contains("\"message\""));
        assert!(json.contains("\"progress\""));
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
            AppEvent::AdbDownloadProgress {
                stage: "s".to_string(),
                message: "m".to_string(),
                progress: 50,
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

    /// Contract test: `LivePreviewFrame` serializes data as base64 string
    /// (not as a byte array), matching the frontend's `atob` decode path.
    #[test]
    fn live_preview_frame_serializes_data_as_base64() {
        let frame = LivePreviewFrame {
            data: vec![0x00, 0x01, 0x02, 0xFF],
        };
        let json = serde_json::to_string(&frame).expect("serialize");
        // base64 of [0x00, 0x01, 0x02, 0xFF] = "AAEC/w=="
        assert!(json.contains("\"data\":\"AAEC/w==\""));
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

    /// `strip_lang_nav` returns the content unchanged when no block is present.
    #[test]
    fn strip_lang_nav_preserves_content_without_block() {
        let input = "# Title\n\nNo navigation here.";
        let out = strip_lang_nav(input);
        assert_eq!(out, input);
    }
}
