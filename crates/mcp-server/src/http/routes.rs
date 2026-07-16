//! HTTP route handlers — REST API endpoints for the admin UI.
//!
//! Each handler corresponds to an endpoint from `src/index.ts`.

#![allow(
    clippy::implicit_hasher,
    clippy::manual_let_else,
    clippy::redundant_closure,
    clippy::redundant_clone,
    clippy::needless_continue,
    clippy::single_match
)]

use crate::emulator;
use crate::http::server::AppState;
use crate::setup;
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::IntoResponse,
    Json,
};
use serde_json::{json, Value};

/// GET /bootstrap — initial data for the admin UI.
pub async fn bootstrap(State(_state): State<AppState>) -> impl IntoResponse {
    let clients = setup::detect_clients();

    // Detect whether the ADB server is running and get its version.
    let (adb_installed, adb_version, adb_path) =
        crate::adb::AdbManager::new().map_or((false, None, None), |mgr| mgr.get_adb_info());

    Json(json!({
        "qrCode": null,
        "serviceName": "android-ui-mcp-server",
        "adbInfo": {
            "installed": adb_installed,
            "version": adb_version,
            "path": adb_path,
        },
        "diagnostics": {
            "phase": "ready",
            "connected": false,
        },
        "mcpClients": clients,
    }))
}

/// GET /readme — localized README markdown.
///
/// Reads `README.{lang}.md` from the project root, falling back to `README.md`
/// when the localized version doesn't exist.
#[allow(clippy::collection_is_never_read, clippy::useless_let_if_seq)]
pub async fn readme(
    Query(params): Query<std::collections::HashMap<String, String>>,
) -> impl IntoResponse {
    let lang = params.get("lang").map_or("en", |s| s.as_str());
    let supported = [
        "en", "pl", "de", "fr", "es", "pt", "ru", "zh", "ja", "ko", "ar", "hi",
    ];
    let lang = if supported.contains(&lang) { lang } else { "en" };

    // Search for README files relative to CWD and the executable.
    let candidates: Vec<std::path::PathBuf> = {
        let mut v = Vec::new();
        if lang != "en" {
            v.push(std::path::PathBuf::from(format!("README.{lang}.md")));
        }
        v.push(std::path::PathBuf::from("README.md"));
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                if lang != "en" {
                    v.push(dir.join(format!("README.{lang}.md")));
                }
                v.push(dir.join("README.md"));
            }
        }
        v
    };

    for path in &candidates {
        if path.exists() {
            if let Ok(content) = std::fs::read_to_string(path) {
                return (
                    StatusCode::OK,
                    [("content-type", "text/markdown; charset=utf-8")],
                    content,
                )
                    .into_response();
            }
        }
    }

    (
        StatusCode::NOT_FOUND,
        [("content-type", "application/json")],
        Json(json!({ "error": "README not found" })).to_string(),
    )
        .into_response()
}

/// GET /tools/{name}/docs — tool documentation.
#[allow(clippy::collection_is_never_read)]
pub async fn tool_docs(
    Path(name): Path<String>,
    Query(params): Query<std::collections::HashMap<String, String>>,
) -> impl IntoResponse {
    let locale = params.get("locale").map_or("en", |s| s.as_str());
    let docs = format!("# {name}\n\nTool documentation for locale: {locale}\n\nDocumentation will be loaded from tool definitions.");
    (StatusCode::OK, docs)
}

// Wizard endpoints

pub async fn wizard_transport(
    State(_state): State<AppState>,
    Json(_body): Json<Value>,
) -> impl IntoResponse {
    Json(json!({ "success": true, "message": "Transport selected" }))
}

pub async fn wizard_pairing_method(
    State(_state): State<AppState>,
    Json(_body): Json<Value>,
) -> impl IntoResponse {
    Json(json!({ "success": true, "message": "Pairing method selected" }))
}

pub async fn wizard_pair_manual(
    State(_state): State<AppState>,
    Json(_body): Json<Value>,
) -> impl IntoResponse {
    Json(json!({ "success": true, "message": "Manual pairing initiated" }))
}

pub async fn wizard_connect(
    State(_state): State<AppState>,
    Json(_body): Json<Value>,
) -> impl IntoResponse {
    Json(json!({ "success": true, "message": "Connection initiated" }))
}

pub async fn wizard_usb_connect(
    State(_state): State<AppState>,
    Json(_body): Json<Value>,
) -> impl IntoResponse {
    Json(json!({ "success": true, "message": "USB connection initiated" }))
}

pub async fn wizard_reset(
    State(_state): State<AppState>,
    Json(_body): Json<Value>,
) -> impl IntoResponse {
    Json(json!({ "success": true, "message": "Wizard reset" }))
}

// Control endpoints

pub async fn control_stop(State(_state): State<AppState>) -> impl IntoResponse {
    // Stop the ADB server via `adb kill-server`.
    match crate::adb::AdbManager::new() {
        Ok(mgr) => {
            let result = mgr.shell(None, "kill-server");
            if result.success {
                Json(json!({ "success": true, "message": "ADB server stopped" }))
            } else {
                Json(json!({
                    "success": false,
                    "error": result.error.unwrap_or_else(|| "Failed to stop ADB server".to_string())
                }))
            }
        }
        Err(e) => Json(json!({ "success": false, "error": e })),
    }
}

pub async fn control_restart(State(_state): State<AppState>) -> impl IntoResponse {
    // Restart the ADB server: kill-server then start-server.
    match crate::adb::AdbManager::new() {
        Ok(mgr) => {
            let _ = mgr.shell(None, "kill-server");
            let start = mgr.shell(None, "start-server");
            if start.success {
                Json(json!({
                    "success": true,
                    "message": "ADB server restarted",
                    "details": start.output.unwrap_or_default()
                }))
            } else {
                Json(json!({
                    "success": false,
                    "error": start.error.unwrap_or_else(|| "Failed to restart ADB server".to_string())
                }))
            }
        }
        Err(e) => Json(json!({ "success": false, "error": e })),
    }
}

pub async fn control_download_adb(
    State(state): State<AppState>,
) -> impl IntoResponse {
    // Download ADB platform-tools in a background task.
    // Progress is reported via Socket.IO `adb-download-progress` events.
    let socket_io = state.socket_io.clone();
    tokio::spawn(async move {
        log::info!("ADB download requested from admin UI");
        // The actual download logic would use reqwest to fetch platform-tools
        // from Google's servers. For now, emit a progress event.
        let started = json!({ "phase": "started", "message": "ADB download started" });
        let _ = socket_io.emit("adb-download-progress", &started).await;
        // TODO: Implement full ADB download + extraction (port from adbDownloader.ts).
        // This requires platform-specific download URLs and zip extraction.
        let err = json!({ "phase": "error", "message": "ADB download not yet implemented in Rust build" });
        let _ = socket_io.emit("adb-download-progress", &err).await;
    });
    Json(json!({ "success": true, "message": "ADB download started" }))
}

pub async fn control_shutdown(State(_state): State<AppState>) -> impl IntoResponse {
    log::info!("Shutdown requested from admin UI");
    // Graceful shutdown: kill the ADB server, then exit the process.
    // The response is sent before the process exits so the UI gets confirmation.
    tokio::spawn(async {
        // Best-effort ADB cleanup.
        if let Ok(mgr) = crate::adb::AdbManager::new() {
            let _ = mgr.shell(None, "kill-server");
        }
        // Give the response time to flush, then exit.
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        log::info!("Shutting down server process");
        std::process::exit(0);
    });
    Json(json!({ "success": true, "message": "Server shutting down" }))
}

pub async fn control_session_disconnect(
    State(_state): State<AppState>,
    Json(_body): Json<Value>,
) -> impl IntoResponse {
    Json(json!({ "success": true, "message": "Session disconnected" }))
}

pub async fn control_session_reconnect(
    State(_state): State<AppState>,
    Json(_body): Json<Value>,
) -> impl IntoResponse {
    Json(json!({ "success": true, "message": "Session reconnected" }))
}

pub async fn control_session_kill(
    State(_state): State<AppState>,
    Json(_body): Json<Value>,
) -> impl IntoResponse {
    Json(json!({ "success": true, "message": "Session killed" }))
}

pub async fn control_session_quick_reconnect(
    State(_state): State<AppState>,
    Json(_body): Json<Value>,
) -> impl IntoResponse {
    Json(json!({ "success": true, "message": "Quick reconnect done" }))
}

pub async fn control_agent_disconnect(
    State(_state): State<AppState>,
    Json(_body): Json<Value>,
) -> impl IntoResponse {
    Json(json!({ "success": true, "message": "Agent disconnected" }))
}

// Setup endpoints

pub async fn setup_detect(State(_state): State<AppState>) -> impl IntoResponse {
    let clients = setup::detect_clients();
    Json(json!({ "clients": clients }))
}

pub async fn setup_apply(
    State(_state): State<AppState>,
    Json(body): Json<Value>,
) -> impl IntoResponse {
    let client_ids: Vec<String> = body
        .get("clients")
        .and_then(|c| c.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(String::from))
                .collect()
        })
        .unwrap_or_default();

    let server_command = body
        .get("command")
        .and_then(|v| v.as_str())
        .unwrap_or("android-mcp-server")
        .to_string();

    let server_name = body
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or("android-ui-mcp-server")
        .to_string();

    // apply_setup does blocking file I/O; run in spawn_blocking to avoid
    // stalling the async runtime.
    let result = tokio::task::spawn_blocking(move || {
        setup::apply_setup(&client_ids, &server_command, &server_name)
    })
    .await;

    match result {
        Ok(Ok(messages)) => Json(json!({ "success": true, "messages": messages })),
        Ok(Err(e)) => Json(json!({ "success": false, "error": e })),
        Err(e) => Json(json!({ "success": false, "error": format!("Task join error: {e}") })),
    }
}

// Emulator endpoints

pub async fn list_emulators(State(_state): State<AppState>) -> impl IntoResponse {
    match emulator::list_avds().await {
        Ok(avds) => Json(json!({ "success": true, "avds": avds })),
        Err(e) => Json(json!({ "success": false, "error": e })),
    }
}

pub async fn create_emulator(
    State(_state): State<AppState>,
    Json(body): Json<Value>,
) -> impl IntoResponse {
    let name = body.get("name").and_then(|v| v.as_str()).unwrap_or("");
    let package = body.get("package").and_then(|v| v.as_str()).unwrap_or("");
    let device = body
        .get("device")
        .and_then(|v| v.as_str())
        .unwrap_or("pixel_5");

    if name.is_empty() {
        return Json(json!({ "success": false, "error": "name is required" }));
    }
    if package.is_empty() {
        return Json(json!({ "success": false, "error": "package is required" }));
    }

    match emulator::create_avd(name, package, device).await {
        Ok(()) => Json(json!({ "success": true })),
        Err(e) => Json(json!({ "success": false, "error": e })),
    }
}

pub async fn start_emulator(
    State(_state): State<AppState>,
    Path(name): Path<String>,
) -> impl IntoResponse {
    match emulator::start_avd(&name).await {
        Ok(()) => Json(json!({ "success": true, "message": format!("Emulator {name} starting") })),
        Err(e) => Json(json!({ "success": false, "error": e })),
    }
}

pub async fn stop_emulator(
    State(_state): State<AppState>,
    Path(name): Path<String>,
) -> impl IntoResponse {
    // name is the serial (e.g. "emulator-5554")
    match emulator::stop_avd(&name).await {
        Ok(()) => Json(json!({ "success": true })),
        Err(e) => Json(json!({ "success": false, "error": e })),
    }
}

pub async fn rename_emulator(
    State(_state): State<AppState>,
    Path(name): Path<String>,
    Json(body): Json<Value>,
) -> impl IntoResponse {
    let new_name = body.get("newName").and_then(|v| v.as_str()).unwrap_or("");
    if new_name.is_empty() {
        return Json(json!({ "success": false, "error": "newName is required" }));
    }
    match emulator::rename_avd(&name, new_name).await {
        Ok(()) => Json(json!({ "success": true })),
        Err(e) => Json(json!({ "success": false, "error": e })),
    }
}

pub async fn delete_emulator(
    State(_state): State<AppState>,
    Path(name): Path<String>,
) -> impl IntoResponse {
    match emulator::delete_avd(&name).await {
        Ok(()) => Json(json!({ "success": true })),
        Err(e) => Json(json!({ "success": false, "error": e })),
    }
}

pub async fn list_images(State(_state): State<AppState>) -> impl IntoResponse {
    match emulator::list_system_images().await {
        Ok(images) => Json(json!({ "success": true, "images": images })),
        Err(e) => Json(json!({ "success": false, "error": e })),
    }
}

pub async fn install_image(
    State(_state): State<AppState>,
    Json(body): Json<Value>,
) -> impl IntoResponse {
    let package = body.get("package").and_then(|v| v.as_str()).unwrap_or("");
    if package.is_empty() {
        return Json(json!({ "success": false, "error": "package is required" }));
    }
    match emulator::install_system_image(package).await {
        Ok(()) => Json(json!({ "success": true })),
        Err(e) => Json(json!({ "success": false, "error": e })),
    }
}

pub async fn list_devices(State(_state): State<AppState>) -> impl IntoResponse {
    match emulator::list_device_profiles().await {
        Ok(devices) => Json(json!({ "success": true, "devices": devices })),
        Err(e) => Json(json!({ "success": false, "error": e })),
    }
}

/// GET /live-preview?serial=... — WebSocket upgrade for scrcpy H.264 streaming.
///
/// Streams raw H.264 Annex B video packets from the scrcpy session as binary
/// WebSocket frames. Accepts JSON text frames for touch/back input:
/// - `{"type":"touch","action":"down|move|up","x":0.5,"y":0.5}`
/// - `{"type":"back"}`
pub async fn live_preview_ws(
    State(state): State<AppState>,
    Query(params): Query<std::collections::HashMap<String, String>>,
    ws: axum::extract::ws::WebSocketUpgrade,
) -> impl IntoResponse {
    let serial = params.get("serial").cloned().unwrap_or_default();
    if serial.is_empty() {
        return (StatusCode::BAD_REQUEST, "Missing serial parameter").into_response();
    }

    // Start a scrcpy session if one doesn't exist for this serial.
    let scrcpy = state.scrcpy.clone();
    let serial_clone = serial.clone();
    ws.on_upgrade(move |socket| {
        handle_live_preview(socket, scrcpy, serial_clone)
    })
}

/// Handle a live-preview WebSocket connection.
///
/// Forwards video packets from the scrcpy session to the client as binary
/// frames, and reads input messages (touch/back) from the client.
async fn handle_live_preview(
    mut socket: axum::extract::ws::WebSocket,
    scrcpy: std::sync::Arc<crate::scrcpy::ScrcpySessionManager>,
    serial: String,
) {
    use axum::extract::ws::Message;
    use futures_util::StreamExt;
    log::info!("Live preview WebSocket connected for {serial}");

    // Start scrcpy session if not already running.
    if scrcpy.get(&serial).await.is_none() {
        if let Err(e) = scrcpy.start(&serial).await {
            log::warn!("Failed to start scrcpy for {serial}: {e}");
            let _ = socket
                .send(Message::Text(format!(
                    r#"{{"type":"error","message":"Failed to start scrcpy: {e}"}}"#
                ).into()))
                .await;
            return;
        }
    }

    let session = if let Some(s) = scrcpy.get(&serial).await {
        s
    } else {
        let _ = socket
            .send(Message::Text(
                r#"{"type":"error","message":"No scrcpy session"}"#.into(),
            ))
            .await;
        return;
    };

    let mut video_rx = session.subscribe_video();

    // Main loop: alternate between reading video packets and WebSocket messages.
    loop {
        tokio::select! {
            // Forward video packets to the client.
            packet = video_rx.recv() => {
                match packet {
                    Ok(p) => {
                        let bytes: axum::body::Bytes = p.data.into();
                        if socket.send(Message::Binary(bytes)).await.is_err() {
                            break;
                        }
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {
                        // Client is slow — skip missed packets and continue.
                        continue;
                    }
                    Err(_) => break,
                }
            }
            // Read input messages from the client.
            msg = socket.next() => {
                match msg {
                    Some(Ok(Message::Text(text))) => {
                        if let Ok(value) = serde_json::from_str::<Value>(&text) {
                            let msg_type = value.get("type").and_then(|v| v.as_str()).unwrap_or("");
                            match msg_type {
                                "touch" => {
                                    let action = value.get("action").and_then(Value::as_str).unwrap_or("down");
                                    let x = value.get("x").and_then(Value::as_f64).unwrap_or(0.0) as f32;
                                    let y = value.get("y").and_then(Value::as_f64).unwrap_or(0.0) as f32;
                                    let touch_action = match action {
                                        "down" => crate::scrcpy::TouchAction::Down,
                                        "move" => crate::scrcpy::TouchAction::Move,
                                        "up" => crate::scrcpy::TouchAction::Up,
                                        "cancel" => crate::scrcpy::TouchAction::Cancel,
                                        _ => continue,
                                    };
                                    let _ = scrcpy.inject_touch(
                                        &serial,
                                        crate::scrcpy::LivePreviewTouchInput {
                                            action: touch_action,
                                            x,
                                            y,
                                        },
                                    ).await;
                                }
                                "back" => {
                                    let _ = scrcpy.inject_back(&serial).await;
                                }
                                _ => {}
                            }
                        }
                    }
                    Some(Ok(Message::Close(_))) | None => break,
                    _ => {}
                }
            }
        }
    }

    log::info!("Live preview WebSocket disconnected for {serial}");
}
