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

use crate::adb::downloader;
use crate::adb::AdbManager;
use crate::diagnostics;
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
use std::net::Ipv4Addr;

fn validate_host(host: &str) -> Result<Ipv4Addr, String> {
    if !host
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
    {
        return Err(format!("Invalid host: {host}"));
    }
    host.parse()
        .map_err(|_| format!("Invalid IPv4 address: {host}"))
}

fn parse_endpoint(id: &str) -> Result<(String, u16), String> {
    let (host, port) = id
        .rsplit_once(':')
        .ok_or_else(|| format!("Endpoint must be in the form IP:PORT, got: {id}"))?;
    validate_host(host)?;
    let port = port.parse().map_err(|_| format!("Invalid port: {port}"))?;
    Ok((host.to_string(), port))
}

/// GET /bootstrap — initial data for the admin UI.
pub async fn bootstrap(State(state): State<AppState>) -> impl IntoResponse {
    Json(state.diagnostics.build_bootstrap_payload().await)
}

/// GET /status — lightweight snapshot for the polling fallback.
pub async fn status(State(state): State<AppState>) -> impl IntoResponse {
    Json(state.diagnostics.build_snapshot().await)
}

/// GET /health — minimal liveness probe.
pub async fn health(State(state): State<AppState>) -> impl IntoResponse {
    let version = env!("CARGO_PKG_VERSION");
    let uptime_ms = state.start_time.elapsed().as_millis();
    Json(json!({
        "status": "ok",
        "version": version,
        "uptimeMs": uptime_ms,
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
    let lang = if supported.contains(&lang) {
        lang
    } else {
        "en"
    };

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

/// GET /tools — list all registered MCP tools (name + description).
///
/// Returns the full catalogue of tools (82 total) so the admin UI can display
/// every tool with its documentation, not just the ones that have been invoked.
pub async fn list_tools(State(state): State<AppState>) -> impl IntoResponse {
    let mut defs = state.tool_registry.list_definitions();
    // Stable, human-friendly ordering: by name.
    defs.sort_by(|a, b| a.name.cmp(&b.name));
    let tools: Vec<serde_json::Value> = defs
        .into_iter()
        .map(|d| {
            json!({
                "name": d.name,
                "description": d.description,
            })
        })
        .collect();
    Json(json!({ "success": true, "tools": tools }))
}

/// GET /tools/{name}/docs — tool documentation.
pub async fn tool_docs(
    Path(name): Path<String>,
    Query(params): Query<std::collections::HashMap<String, String>>,
    State(_state): State<AppState>,
) -> impl IntoResponse {
    let locale = params.get("locale").map_or("en", String::as_str);
    let supported = [
        "en", "pl", "de", "fr", "es", "pt", "ru", "zh", "ja", "ko", "ar", "hi",
    ];
    if !supported.contains(&locale) {
        return (
            StatusCode::BAD_REQUEST,
            format!("Unsupported locale: {locale}"),
        )
            .into_response();
    }

    let roots = [
        std::path::PathBuf::from("docs/tools"),
        std::env::current_exe()
            .ok()
            .and_then(|path| path.parent().map(|dir| dir.join("docs/tools")))
            .unwrap_or_default(),
    ];
    let Some(path) = roots
        .iter()
        .map(|root| root.join(locale).join(format!("{name}.md")))
        .find(|path| path.is_file())
    else {
        return (
            StatusCode::NOT_FOUND,
            format!("Documentation not found for tool {name} in locale {locale}"),
        )
            .into_response();
    };

    match std::fs::read_to_string(&path) {
        Ok(content) => (
            StatusCode::OK,
            [("content-type", "text/markdown; charset=utf-8")],
            content,
        )
            .into_response(),
        Err(error) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Failed to read tool documentation: {error}"),
        )
            .into_response(),
    }
}

// Wizard endpoints

pub async fn wizard_transport(
    State(state): State<AppState>,
    Json(body): Json<Value>,
) -> impl IntoResponse {
    let transport = body
        .get("transport")
        .and_then(Value::as_str)
        .unwrap_or("wifi");
    state
        .diagnostics
        .set_transport(Some(transport.to_string()))
        .await;
    if transport == "usb" {
        state.diagnostics.set_phase("waiting-manual-fallback").await;
        state
            .diagnostics
            .set_status(
                "info",
                "USB selected. Connect your phone via cable and click Connect.",
            )
            .await;
    } else {
        state.diagnostics.set_phase("waiting-pairing-method").await;
        state
            .diagnostics
            .set_status(
                "info",
                "WiFi selected. Waiting for pairing method (QR / manual).",
            )
            .await;
    }
    state
        .diagnostics
        .log(format!("Wizard transport selected: {transport}"));
    Json(json!({ "success": true, "transport": transport }))
}

pub async fn wizard_pairing_method(
    State(state): State<AppState>,
    Json(body): Json<Value>,
) -> impl IntoResponse {
    let method = body
        .get("method")
        .and_then(Value::as_str)
        .unwrap_or("manual");
    state
        .diagnostics
        .set_pairing_method(Some(method.to_string()))
        .await;
    if method == "qr" {
        state
            .diagnostics
            .set_phase("discovering-pairing-endpoint")
            .await;
        state
            .diagnostics
            .set_status("info", "Scanning mDNS for QR pairing service.")
            .await;
        // Regenerate the QR code so this pairing cycle has a fresh payload.
        let qr = generate_fresh_qr();
        state.diagnostics.set_qr_image_data_url(qr).await;
    } else {
        state.diagnostics.set_phase("pairing").await;
        state
            .diagnostics
            .set_status("info", "Manual pairing: waiting for IP/PORT/CODE.")
            .await;
    }
    state
        .diagnostics
        .log(format!("Wizard pairing method selected: {method}"));
    Json(json!({ "success": true, "method": method }))
}

fn generate_fresh_qr() -> String {
    use base64::Engine;
    let service_suffix: String = uuid::Uuid::new_v4()
        .to_string()
        .replace('-', "")
        .chars()
        .take(10)
        .collect();
    let password: String = (0..12)
        .map(|_| (b'!' + (rand::random::<u8>() % 86)) as char)
        .collect();
    let payload = format!("WIFI:T:ADB;S:studio-{service_suffix};P:{password};;");
    qrcode::QrCode::new(&payload).map_or_else(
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

pub async fn wizard_pair_manual(
    State(state): State<AppState>,
    Json(body): Json<Value>,
) -> impl IntoResponse {
    let pairing_ip = body
        .get("pairingIp")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let pairing_port = body
        .get("pairingPort")
        .and_then(serde_json::Value::as_u64)
        .and_then(|v| u16::try_from(v).ok())
        .unwrap_or(0);
    let pairing_code = body
        .get("pairingCode")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();

    if pairing_ip.is_empty() || pairing_port == 0 || pairing_code.is_empty() {
        state
            .diagnostics
            .set_status("error", "Incomplete manual pairing data.")
            .await;
        return Json(
            json!({ "success": false, "error": "pairingIp, pairingPort and pairingCode are required" }),
        );
    }

    if let Err(e) = validate_host(&pairing_ip) {
        state.diagnostics.set_status("error", &e).await;
        return Json(json!({ "success": false, "error": e }));
    }

    let pairing_ip_task = pairing_ip.clone();
    let pairing_code_task = pairing_code.clone();
    let result = tokio::task::spawn_blocking(move || {
        let mgr = AdbManager::new()?;
        let r = mgr.pair(&pairing_ip_task, pairing_port, &pairing_code_task);
        if r.success {
            Ok(())
        } else {
            Err(r.error.unwrap_or_else(|| "pair failed".to_string()))
        }
    })
    .await;

    match result {
        Ok(Ok(())) => {
            state
                .diagnostics
                .set_phase("waiting-connect-endpoint")
                .await;
            state
                .diagnostics
                .set_status(
                    "info",
                    &format!("Manual pairing successful: {pairing_ip}:{pairing_port}"),
                )
                .await;
            Json(json!({ "success": true, "message": "Manual pairing successful" }))
        }
        Ok(Err(e)) => {
            let err = e.clone();
            state
                .diagnostics
                .set_status("error", &format!("Manual pairing failed: {err}"))
                .await;
            Json(json!({ "success": false, "error": err }))
        }
        Err(e) => {
            let err = e.to_string();
            state
                .diagnostics
                .set_status("error", &format!("Manual pairing failed: {err}"))
                .await;
            Json(json!({ "success": false, "error": err }))
        }
    }
}

pub async fn wizard_connect(
    State(state): State<AppState>,
    Json(body): Json<Value>,
) -> impl IntoResponse {
    let connect_ip = body
        .get("connectIp")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let connect_port = body
        .get("connectPort")
        .and_then(serde_json::Value::as_u64)
        .and_then(|v| u16::try_from(v).ok())
        .unwrap_or(0);

    if connect_ip.is_empty() || connect_port == 0 {
        state
            .diagnostics
            .set_status("error", "Final Connect IP/PORT was not provided.")
            .await;
        return Json(
            json!({ "success": false, "error": "connectIp and connectPort are required" }),
        );
    }

    if let Err(e) = validate_host(&connect_ip) {
        state.diagnostics.set_status("error", &e).await;
        return Json(json!({ "success": false, "error": e }));
    }

    let connect_ip_task = connect_ip.clone();
    let result = tokio::task::spawn_blocking(move || {
        let mgr = AdbManager::new()?;
        let r = mgr.remote_connect(&connect_ip_task, connect_port);
        if r.success {
            Ok(())
        } else {
            Err(r.error.unwrap_or_else(|| "connect failed".to_string()))
        }
    })
    .await;

    match result {
        Ok(Ok(())) => {
            state.diagnostics.set_phase("finished").await;
            state
                .diagnostics
                .set_status("info", &format!("Connected to {connect_ip}:{connect_port}"))
                .await;
            Json(json!({ "success": true, "message": "Connected" }))
        }
        Ok(Err(e)) => {
            let err = e.clone();
            state
                .diagnostics
                .set_status("error", &format!("Connect failed: {err}"))
                .await;
            Json(json!({ "success": false, "error": err }))
        }
        Err(e) => {
            let err = e.to_string();
            state
                .diagnostics
                .set_status("error", &format!("Connect failed: {err}"))
                .await;
            Json(json!({ "success": false, "error": err }))
        }
    }
}

pub async fn wizard_usb_connect(State(state): State<AppState>) -> impl IntoResponse {
    state.diagnostics.set_phase("connecting").await;
    state
        .diagnostics
        .set_status("info", "Connecting to USB device…")
        .await;
    state.diagnostics.log("USB connect requested from wizard.");

    // For USB devices, call `adb reconnect offline` to bring back any
    // offline USB devices, then refresh the session list.
    let result = tokio::task::spawn_blocking(|| match AdbManager::new() {
        Ok(mgr) => mgr.reconnect_offline(),
        Err(e) => crate::adb::AdbResult {
            success: false,
            output: None,
            error: Some(e),
        },
    })
    .await;

    match result {
        Ok(r) if r.success => {
            state.diagnostics.set_phase("finished").await;
            state
                .diagnostics
                .set_status("info", "USB device connected.")
                .await;
            state.diagnostics.log("USB reconnect_offline succeeded.");
            let diag = state.diagnostics.clone();
            tokio::spawn(async move {
                diagnostics::refresh_active_sessions(&diag).await;
            });
            Json(json!({ "success": true, "message": "USB device connected" }))
        }
        Ok(r) => {
            let msg = r.error.unwrap_or_else(|| "Unknown error".to_string());
            state.diagnostics.set_phase("init").await;
            state
                .diagnostics
                .set_status("error", &format!("USB connect failed: {msg}"))
                .await;
            Json(json!({ "success": false, "error": msg }))
        }
        Err(e) => {
            state.diagnostics.set_phase("init").await;
            Json(json!({ "success": false, "error": format!("Task join error: {e}") }))
        }
    }
}

pub async fn wizard_reset(State(state): State<AppState>) -> impl IntoResponse {
    // Disconnect all active WiFi sessions before resetting wizard state.
    let sessions = state.diagnostics.build_snapshot().await.active_sessions;
    let wifi_sessions: Vec<_> = sessions
        .iter()
        .filter(|s| s.transport == "wifi")
        .filter_map(|s| {
            s.endpoint
                .as_ref()
                .and_then(|ep| ep.split_once(':'))
                .map(|(host, port)| (host.to_string(), port.parse::<u16>().unwrap_or(0)))
        })
        .collect();

    if !wifi_sessions.is_empty() {
        let count = wifi_sessions.len();
        tokio::task::spawn_blocking(move || {
            if let Ok(mgr) = AdbManager::new() {
                for (host, port) in &wifi_sessions {
                    let _ = mgr.remote_disconnect(host, *port);
                }
            }
            log::info!("Wizard reset: disconnected {count} WiFi session(s)");
        });
        state.diagnostics.log(format!(
            "Wizard reset: disconnecting {count} WiFi session(s)."
        ));
    }

    state.diagnostics.set_phase("init").await;
    state.diagnostics.set_transport(None).await;
    state.diagnostics.set_pairing_method(None).await;
    state.diagnostics.set_suggested_connect_address(None).await;
    state
        .diagnostics
        .set_status("info", "Waiting for transport choice (USB/WiFi).")
        .await;
    state.diagnostics.log("Wizard reset.");

    // Refresh sessions in background
    let diag = state.diagnostics.clone();
    tokio::spawn(async move {
        diagnostics::refresh_active_sessions(&diag).await;
    });

    Json(json!({ "success": true, "message": "Wizard reset" }))
}

// Control endpoints

pub async fn control_stop(State(state): State<AppState>) -> impl IntoResponse {
    state
        .diagnostics
        .log("ADB server stopped from Web UI panel.");
    match AdbManager::new() {
        Ok(mgr) => {
            let result = mgr.kill_server();
            if result.success {
                state
                    .diagnostics
                    .set_adb_info(false, None, None, None)
                    .await;
                state.diagnostics.set_adb_pid(None).await;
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

pub async fn control_restart(State(state): State<AppState>) -> impl IntoResponse {
    state
        .diagnostics
        .log("ADB server restarted from Web UI panel.");
    match AdbManager::new() {
        Ok(mgr) => {
            let _ = mgr.kill_server();
            let start = mgr.start_server(None);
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

pub async fn control_log_clear(State(state): State<AppState>) -> impl IntoResponse {
    state.diagnostics.clear_logs().await;
    Json(json!({ "success": true, "message": "Logs cleared" }))
}

pub async fn control_download_adb(State(state): State<AppState>) -> impl IntoResponse {
    state
        .diagnostics
        .log("ADB download requested from admin UI.");
    let socket_io = state.socket_io.clone();
    let diagnostics = state.diagnostics.clone();

    tokio::spawn(async move {
        let started =
            json!({ "stage": "downloading", "message": "ADB download started", "progress": 0 });
        let _ = socket_io.emit("adb-download-progress", &started).await;

        diagnostics
            .set_adb_info(
                false,
                None,
                Some("Downloading platform-tools...".to_string()),
                None,
            )
            .await;

        let progress_io = socket_io.clone();
        let result = downloader::download_and_extract(move |downloaded, total| {
            let percent = total.map_or(0, |t| (downloaded * 100) / t.max(1));
            let payload = json!({
                "stage": "downloading",
                "message": format!("Downloaded {downloaded} / {total:?}"),
                "progress": percent,
            });
            let socket_io = progress_io.clone();
            let _handle = tokio::spawn(async move {
                let _ = socket_io.emit("adb-download-progress", &payload).await;
            });
        })
        .await;

        match result {
            Ok(adb_path) => {
                diagnostics.log(format!(
                    "ADB platform-tools downloaded to {}",
                    adb_path.display()
                ));
                let adb_path_str = adb_path.to_string_lossy().into_owned();
                diagnostics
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
                        Err(e) => crate::adb::AdbResult::err(e),
                    }
                })
                .await;

                let (installed, version, message) = match start_result {
                    Ok(adb_result) if adb_result.success => {
                        // Query version to confirm the server is responding.
                        let version = tokio::task::spawn_blocking(|| {
                            let mgr = AdbManager::new()?;
                            let (_, v, _) = mgr.get_adb_info();
                            Ok::<_, String>(v)
                        })
                        .await;
                        let version = version.ok().and_then(std::result::Result::ok).flatten();
                        (true, version, Some("ADB server started".to_string()))
                    }
                    Ok(adb_result) => (false, None, adb_result.error),
                    Err(e) => (false, None, Some(e.to_string())),
                };

                diagnostics
                    .set_adb_info(
                        installed,
                        version.clone(),
                        message.clone(),
                        Some(adb_path_str),
                    )
                    .await;

                // Detect and store the ADB server PID so the UI can display it.
                // The periodic refresh_active_sessions also does this, but we
                // set it here so the PID is available immediately after start.
                let pid = if installed {
                    tokio::task::spawn_blocking(|| crate::diagnostics::detect_adb_pid_public())
                        .await
                        .ok()
                        .flatten()
                } else {
                    None
                };
                diagnostics.set_adb_pid(pid).await;

                // Emit adb-runtime-update so the frontend refreshes the ADB
                // widget (version/path/pid/host/port) without a page reload.
                let adb_runtime = diagnostics.build_adb_runtime().await;
                let _ = socket_io.emit("adb-runtime-update", &adb_runtime).await;

                let final_payload = if installed {
                    json!({ "stage": "done", "message": message.unwrap_or_default(), "progress": 100 })
                } else {
                    json!({ "stage": "error", "message": message.unwrap_or_else(|| "Failed to start ADB server".to_string()), "progress": 0 })
                };
                let _ = socket_io
                    .emit("adb-download-progress", &final_payload)
                    .await;
            }
            Err(e) => {
                diagnostics
                    .set_adb_info(false, None, Some(e.clone()), None)
                    .await;
                let err = json!({ "stage": "error", "message": e, "progress": 0 });
                let _ = socket_io.emit("adb-download-progress", &err).await;
            }
        }
    });

    Json(json!({ "success": true, "message": "ADB download started" }))
}

pub async fn control_shutdown(State(_state): State<AppState>) -> impl IntoResponse {
    log::info!("Shutdown requested from admin UI");
    tokio::spawn(async {
        if let Ok(mgr) = AdbManager::new() {
            let _ = mgr.kill_server();
        }
        // Remove the dashboard port file (same as graceful shutdown handler).
        let port_file = std::env::temp_dir().join("android-ui-mcp-server.dashboard-port");
        if port_file.exists() {
            let _ = std::fs::remove_file(&port_file);
        }
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        log::info!("Shutting down server process");
        std::process::exit(0);
    });
    Json(json!({ "success": true, "message": "Server shutting down" }))
}

pub async fn control_session_disconnect(
    State(state): State<AppState>,
    Json(body): Json<Value>,
) -> impl IntoResponse {
    let id = body.get("id").and_then(Value::as_str).unwrap_or("");
    if id.is_empty() {
        return Json(json!({ "success": false, "error": "id is required" }));
    }

    if id.contains(':') {
        if let Ok((host, port)) = parse_endpoint(id) {
            if let Ok(mgr) = AdbManager::new() {
                let _ = mgr.remote_disconnect(&host, port);
            }
        }
    }
    state.diagnostics.log(format!("Session disconnected: {id}"));
    Json(json!({ "success": true, "message": "Session disconnected" }))
}

pub async fn control_session_reconnect(
    State(state): State<AppState>,
    Json(body): Json<Value>,
) -> impl IntoResponse {
    let id = body.get("id").and_then(Value::as_str).unwrap_or("");
    if id.is_empty() {
        return Json(json!({ "success": false, "error": "id is required" }));
    }

    if id.contains(':') {
        if let Ok((host, port)) = parse_endpoint(id) {
            if let Ok(mgr) = AdbManager::new() {
                let _ = mgr.remote_connect(&host, port);
            }
        }
    } else if let Ok(mgr) = AdbManager::new() {
        let _ = mgr.reconnect_offline();
    }
    state.diagnostics.clear_manual_disconnect(id).await;
    state.diagnostics.log(format!("Session reconnected: {id}"));
    Json(json!({ "success": true, "message": "Session reconnected" }))
}

pub async fn control_session_kill(
    State(state): State<AppState>,
    Json(body): Json<Value>,
) -> impl IntoResponse {
    let id = body.get("id").and_then(Value::as_str).unwrap_or("");
    if id.is_empty() {
        return Json(json!({ "success": false, "error": "id is required" }));
    }

    if id.contains(':') {
        if let Ok((host, port)) = parse_endpoint(id) {
            if let Ok(mgr) = AdbManager::new() {
                let _ = mgr.remote_disconnect(&host, port);
            }
        }
    }
    state.diagnostics.log(format!("Session killed: {id}"));
    Json(json!({ "success": true, "message": "Session killed" }))
}

pub async fn control_session_kill_no_reconnect(
    State(state): State<AppState>,
    Json(body): Json<Value>,
) -> impl IntoResponse {
    let id = body.get("id").and_then(Value::as_str).unwrap_or("");
    if id.is_empty() {
        return Json(json!({ "success": false, "error": "id is required" }));
    }

    state.diagnostics.mark_manual_disconnect(id).await;
    if id.contains(':') {
        if let Ok((host, port)) = parse_endpoint(id) {
            if let Ok(mgr) = AdbManager::new() {
                let _ = mgr.remote_disconnect(&host, port);
            }
        }
    }
    state
        .diagnostics
        .log(format!("Session killed with no reconnect: {id}"));
    Json(json!({ "success": true, "message": "Session killed" }))
}

pub async fn control_session_quick_reconnect(State(_state): State<AppState>) -> impl IntoResponse {
    match AdbManager::new() {
        Ok(mgr) => {
            let _ = mgr.reconnect_offline();
            Json(json!({ "success": true, "message": "Quick reconnect done" }))
        }
        Err(e) => Json(json!({ "success": false, "error": e })),
    }
}

pub async fn control_session_reconnect_endpoint(
    State(state): State<AppState>,
    Json(body): Json<Value>,
) -> impl IntoResponse {
    let connect_ip = body
        .get("connectIp")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let connect_port = body
        .get("connectPort")
        .and_then(serde_json::Value::as_u64)
        .and_then(|v| u16::try_from(v).ok())
        .unwrap_or(0);

    if connect_ip.is_empty() || connect_port == 0 {
        return Json(
            json!({ "success": false, "error": "connectIp and connectPort are required" }),
        );
    }

    if let Err(e) = validate_host(&connect_ip) {
        return Json(json!({ "success": false, "error": e }));
    }

    let connect_ip_task = connect_ip.clone();
    let result = tokio::task::spawn_blocking(move || {
        let mgr = AdbManager::new()?;
        let r = mgr.remote_connect(&connect_ip_task, connect_port);
        if r.success {
            Ok(())
        } else {
            Err(r.error.unwrap_or_else(|| "connect failed".to_string()))
        }
    })
    .await;

    match result {
        Ok(Ok(())) => {
            state
                .diagnostics
                .log(format!("Connected to {connect_ip}:{connect_port}"));
            Json(json!({ "success": true, "message": "Connected" }))
        }
        Ok(Err(e)) => {
            let err = e.clone();
            Json(json!({ "success": false, "error": err }))
        }
        Err(e) => {
            let err = e.to_string();
            Json(json!({ "success": false, "error": err }))
        }
    }
}

pub async fn control_agent_disconnect(
    State(state): State<AppState>,
    Json(body): Json<Value>,
) -> impl IntoResponse {
    let id = body.get("id").and_then(Value::as_str).unwrap_or("");
    if id.is_empty() {
        return Json(json!({ "success": false, "error": "Agent id is required" }));
    }
    state.diagnostics.remove_ai_agent(id).await;
    state.diagnostics.log(format!("Agent disconnected: {id}"));
    Json(json!({ "success": true, "message": "Agent disconnected" }))
}

// Setup endpoints

pub async fn setup_detect(State(_state): State<AppState>) -> impl IntoResponse {
    let clients = setup::detect_clients();
    Json(clients)
}

pub async fn setup_apply(
    State(_state): State<AppState>,
    Json(body): Json<Value>,
) -> impl IntoResponse {
    let client_ids: Vec<String> = body
        .get("ids")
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

    let result = tokio::task::spawn_blocking(move || {
        setup::apply_setup(&client_ids, &server_command, &server_name)
    })
    .await;

    match result {
        Ok(Ok(results)) => Json(json!(results)),
        Ok(Err(e)) => Json(
            json!([{ "id": "", "ok": false, "created": false, "configPath": null, "error": e }]),
        ),
        Err(e) => Json(
            json!([{ "id": "", "ok": false, "created": false, "configPath": null, "error": format!("Task join error: {e}") }]),
        ),
    }
}

// Emulator endpoints

pub async fn create_emulator(
    State(state): State<AppState>,
    Json(body): Json<Value>,
) -> impl IntoResponse {
    let name = body.get("name").and_then(|v| v.as_str()).unwrap_or("");
    let package = body
        .get("package")
        .and_then(|v| v.as_str())
        .or_else(|| body.get("imagePath").and_then(|v| v.as_str()))
        .unwrap_or("");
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
        Ok(()) => {
            refresh_and_broadcast_emulators(&state).await;
            Json(json!({ "success": true }))
        }
        Err(e) => Json(json!({ "success": false, "error": e })),
    }
}

pub async fn install_image(
    State(state): State<AppState>,
    Json(body): Json<Value>,
) -> impl IntoResponse {
    let package = body
        .get("package")
        .and_then(|v| v.as_str())
        .or_else(|| body.get("imagePath").and_then(|v| v.as_str()))
        .unwrap_or("");
    if package.is_empty() {
        return Json(json!({ "success": false, "error": "package is required" }));
    }

    // Stream sdkmanager output to the frontend via Socket.IO so the user sees
    // real-time download progress instead of a static "Installing..." message.
    // install_system_image_streaming is async (uses tokio I/O), so we await it
    // directly — no spawn_blocking needed.
    let socket_io = state.socket_io.clone();
    let package_owned = package.to_string();
    let package_for_closure = package_owned.clone();
    let result = emulator::install_system_image_streaming(&package_owned, move |line| {
        let payload = json!({
            "type": "progress",
            "package": package_for_closure,
            "line": line,
        });
        let io = socket_io.clone();
        tokio::spawn(async move {
            let _ = io.emit("image-install-progress", &payload).await;
        });
    })
    .await;

    match result {
        Ok(()) => {
            let _ = state
                .socket_io
                .emit(
                    "image-install-progress",
                    &json!({ "type": "done", "package": package }),
                )
                .await;
            Json(json!({ "success": true }))
        }
        Err(e) => {
            let _ = state
                .socket_io
                .emit(
                    "image-install-progress",
                    &json!({ "type": "error", "package": package, "error": &e }),
                )
                .await;
            Json(json!({ "success": false, "error": e }))
        }
    }
}

pub async fn list_emulators(State(state): State<AppState>) -> impl IntoResponse {
    log::debug!("[HTTP] GET /emulators — serving from cache");
    // Trigger a refresh if the cache has never been populated (e.g. the
    // broadcaster hasn't completed its first tick yet). This keeps the REST
    // endpoint useful for non-socket clients while avoiding a subprocess
    // spawn on every request once the cache is warm.
    let (avds, error) = state.emulators.snapshot().await;
    if avds.is_empty() && error.is_none() {
        // Best-effort one-shot refresh; ignore the change-detection result.
        let _ = state.emulators.refresh().await;
        let (avds2, error2) = state.emulators.snapshot().await;
        return error2.map_or_else(
            || {
                log::debug!(
                    "[HTTP] GET /emulators — found {} AVDs (after refresh)",
                    avds2.len()
                );
                Json(json!({ "success": true, "avds": avds2 }))
            },
            |e| {
                log::warn!("[HTTP] GET /emulators — error: {e}");
                Json(json!({ "success": false, "error": e }))
            },
        );
    }
    error.map_or_else(
        || {
            log::debug!("[HTTP] GET /emulators — found {} AVDs (cached)", avds.len());
            Json(json!({ "success": true, "avds": avds }))
        },
        |e| {
            log::warn!("[HTTP] GET /emulators — cached error: {e}");
            Json(json!({ "success": false, "error": e }))
        },
    )
}

/// Refresh the emulator cache and broadcast the updated list via Socket.IO.
/// Called after mutating actions (start/stop/rename/delete/create) so clients
/// see the new state immediately without polling.
async fn refresh_and_broadcast_emulators(state: &AppState) {
    let _ = state.emulators.refresh().await;
    let (avds, error) = state.emulators.snapshot().await;
    let payload = json!({
        "success": error.is_none(),
        "avds": avds,
        "error": error,
    });
    let _ = state.socket_io.emit("emulators-update", &payload).await;
}

/// POST /emulators/refresh — force an AVD list refresh and broadcast.
pub async fn refresh_emulators(State(state): State<AppState>) -> impl IntoResponse {
    log::info!("[HTTP] POST /emulators/refresh — forcing refresh");
    refresh_and_broadcast_emulators(&state).await;
    let (avds, error) = state.emulators.snapshot().await;
    error.map_or_else(
        || Json(json!({ "success": true, "avds": avds })),
        |e| Json(json!({ "success": false, "error": e })),
    )
}

pub async fn start_emulator(
    State(state): State<AppState>,
    Path(name): Path<String>,
) -> impl IntoResponse {
    match emulator::start_avd(&name).await {
        Ok(()) => {
            // The emulator takes 10-30s to boot and appear in `adb devices`.
            // Refresh once now (will likely show "stopped" since the emulator
            // hasn't registered with ADB yet), then spawn a polling task that
            // refreshes every 3s for up to 90s. Each refresh broadcasts the
            // updated list via Socket.IO, so the frontend label flips to
            // "running" as soon as ADB detects the emulator.
            refresh_and_broadcast_emulators(&state).await;

            let state_clone = state.clone();
            let avd_name = name.clone();
            tokio::spawn(async move {
                let mut elapsed = 0u64;
                while elapsed < 90 {
                    tokio::time::sleep(std::time::Duration::from_secs(3)).await;
                    elapsed += 3;
                    refresh_and_broadcast_emulators(&state_clone).await;
                    // Check if the emulator is now running — if so, stop polling.
                    let (avds, _) = state_clone.emulators.snapshot().await;
                    if avds.iter().any(|a| a.name == avd_name && a.running) {
                        log::info!(
                            "[EMULATOR] {avd_name} detected as running after {elapsed}s — stopping poll"
                        );
                        break;
                    }
                }
            });

            Json(json!({ "success": true, "message": format!("Emulator {name} starting") }))
        }
        Err(e) => Json(json!({ "success": false, "error": e })),
    }
}

pub async fn stop_emulator(
    State(state): State<AppState>,
    Path(_name): Path<String>,
    Json(body): Json<Value>,
) -> impl IntoResponse {
    // The frontend sends the emulator serial in the request body, since
    // stop_avd requires a serial (e.g. "emulator-5554"), not an AVD name.
    let serial = body.get("serial").and_then(Value::as_str).unwrap_or("");
    if serial.is_empty() {
        return Json(
            json!({ "success": false, "error": "serial is required in the request body" }),
        );
    }
    // Validate serial format — only alphanumeric, hyphens, and dots to prevent
    // command injection via the emulator serial parameter.
    if !serial
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.')
    {
        return Json(json!({ "success": false, "error": "Invalid serial format" }));
    }
    match emulator::stop_avd(serial).await {
        Ok(()) => {
            refresh_and_broadcast_emulators(&state).await;
            Json(json!({ "success": true }))
        }
        Err(e) => Json(json!({ "success": false, "error": e })),
    }
}

pub async fn rename_emulator(
    State(state): State<AppState>,
    Path(name): Path<String>,
    Json(body): Json<Value>,
) -> impl IntoResponse {
    let new_name = body.get("newName").and_then(|v| v.as_str()).unwrap_or("");
    if new_name.is_empty() {
        return Json(json!({ "success": false, "error": "newName is required" }));
    }
    match emulator::rename_avd(&name, new_name).await {
        Ok(()) => {
            refresh_and_broadcast_emulators(&state).await;
            Json(json!({ "success": true }))
        }
        Err(e) => Json(json!({ "success": false, "error": e })),
    }
}

pub async fn delete_emulator(
    State(state): State<AppState>,
    Path(name): Path<String>,
) -> impl IntoResponse {
    match emulator::delete_avd(&name).await {
        Ok(()) => {
            refresh_and_broadcast_emulators(&state).await;
            Json(json!({ "success": true }))
        }
        Err(e) => Json(json!({ "success": false, "error": e })),
    }
}

pub async fn list_images(State(_state): State<AppState>) -> impl IntoResponse {
    log::info!("[HTTP] GET /emulators/images — listing system images");
    match emulator::list_system_images().await {
        Ok(images) => {
            log::info!(
                "[HTTP] GET /emulators/images — found {} images",
                images.len()
            );
            Json(json!({ "success": true, "images": images }))
        }
        Err(e) => {
            log::warn!("[HTTP] GET /emulators/images — error: {e}");
            Json(json!({ "success": false, "error": e }))
        }
    }
}

pub async fn list_devices(State(_state): State<AppState>) -> impl IntoResponse {
    match emulator::list_device_profiles().await {
        Ok(profiles) => {
            // Frontend expects string[] (device IDs), not DeviceProfile objects.
            let ids: Vec<String> = profiles.into_iter().map(|p| p.id).collect();
            Json(json!({ "success": true, "devices": ids }))
        }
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
    ws.on_upgrade(move |socket| handle_live_preview(socket, scrcpy, serial_clone))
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
        // Notify the client that we're starting the scrcpy server — this can
        // take 10-15 seconds (push jar, reverse tunnel, wait for video socket).
        let _ = socket
            .send(Message::Text(
                r#"{"type":"status","message":"Starting scrcpy server..."}"#.into(),
            ))
            .await;
        if let Err(e) = scrcpy.start(&serial).await {
            log::warn!("Failed to start scrcpy for {serial}: {e}");
            let err_payload = json!({
                "type": "error",
                "message": format!("Failed to start scrcpy: {e}"),
            });
            let _ = socket
                .send(Message::Text(err_payload.to_string().into()))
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
    // Stop the scrcpy session to clean up the ADB reverse tunnel and the
    // scrcpy-server process on the device. Without this, disconnecting the
    // WebSocket would leave the session running indefinitely.
    let _ = scrcpy.stop(&serial).await;
}
