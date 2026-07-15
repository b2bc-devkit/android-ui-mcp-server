//! HTTP route handlers — REST API endpoints for the admin UI.
//!
//! Each handler corresponds to an endpoint from `src/index.ts`.

#![allow(clippy::implicit_hasher)]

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
#[allow(clippy::collection_is_never_read, clippy::useless_let_if_seq)]
pub async fn readme(
    Query(params): Query<std::collections::HashMap<String, String>>,
) -> impl IntoResponse {
    let lang = params.get("lang").map_or("en", |s| s.as_str());
    // TODO: Read localized README from resources
    let content = format!("# Android UI MCP Server\n\nLanguage: {lang}\n\nREADME content will be loaded from resources.");
    (StatusCode::OK, content)
}

/// GET /tools/:name/docs — tool documentation.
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
    // TODO: Stop ADB server
    Json(json!({ "success": true, "message": "ADB server stopped" }))
}

pub async fn control_restart(State(_state): State<AppState>) -> impl IntoResponse {
    // TODO: Restart ADB server
    Json(json!({ "success": true, "message": "ADB server restarted" }))
}

pub async fn control_download_adb(State(_state): State<AppState>) -> impl IntoResponse {
    // TODO: Download ADB platform-tools
    Json(json!({ "success": true, "message": "ADB download started" }))
}

pub async fn control_shutdown(State(_state): State<AppState>) -> impl IntoResponse {
    // TODO: Graceful shutdown
    log::info!("Shutdown requested");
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
pub async fn live_preview_ws(
    State(_state): State<AppState>,
    Query(params): Query<std::collections::HashMap<String, String>>,
) -> impl IntoResponse {
    let serial = params.get("serial").cloned().unwrap_or_default();
    if serial.is_empty() {
        return (StatusCode::BAD_REQUEST, "Missing serial parameter").into_response();
    }

    // TODO: WebSocket upgrade — stream H.264 packets from scrcpy session
    // For now, return a placeholder
    (
        StatusCode::OK,
        format!("Live preview for {serial} — WebSocket endpoint pending implementation"),
    )
        .into_response()
}
