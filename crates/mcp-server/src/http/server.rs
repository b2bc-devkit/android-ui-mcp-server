//! HTTP server — axum + socketioxide for the admin dashboard.
//!
//! Replaces the HTTP server in `src/index.ts` (6 036 lines). Serves:
//! - Static React UI from `ui/dist/`
//! - REST API endpoints (/bootstrap, /wizard/*, /control/*, /setup/*, /emulators/*)
//! - Socket.IO server (diagnostic-snapshot, diagnostic-log events)
//! - WebSocket endpoint for live preview (/live-preview?serial=...)

use crate::diagnostics::Diagnostics;
use crate::emulator::EmulatorCache;
use crate::scrcpy::ScrcpySessionManager;
use crate::tools::registry::ToolRegistry;
use axum::{
    routing::{delete, get, post},
    Router,
};
use socketioxide::{extract::SocketRef, SocketIo};
use std::sync::Arc;
use tower_http::compression::CompressionLayer;
use tower_http::cors::{AllowOrigin, CorsLayer};
use tower_http::services::ServeDir;

/// Shared application state for HTTP handlers.
#[derive(Clone)]
pub struct AppState {
    pub socket_io: SocketIo,
    pub scrcpy: Arc<ScrcpySessionManager>,
    pub diagnostics: Arc<Diagnostics>,
    pub tool_registry: Arc<ToolRegistry>,
    pub emulators: EmulatorCache,
    pub start_time: std::time::Instant,
}

/// Find the UI dist directory — searches common locations since CWD varies
/// between dev (`cargo run`) and installed (Tauri app) contexts.
///
/// If `explicit_path` is provided (e.g. Tauri's resource dir), it takes priority.
fn find_ui_dist(explicit_path: Option<&std::path::Path>) -> std::path::PathBuf {
    if let Some(p) = explicit_path {
        if p.exists() {
            return p.to_path_buf();
        }
        // In dev mode the Tauri resource_dir() resolves to the debug/release
        // target directory, where `ui/dist` does not exist. The fallback
        // candidates below handle the dev case, so this is expected — log at
        // debug level instead of spamming the console with a warning.
        log::debug!(
            "Explicit UI dist path does not exist, falling back: {}",
            p.display()
        );
    }
    let candidates = [
        // Dev: run from src-tauri/ or project root
        std::path::PathBuf::from("../ui/dist"),
        std::path::PathBuf::from("ui/dist"),
        // Installed: relative to the executable
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("ui/dist")))
            .unwrap_or_default(),
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("../ui/dist")))
            .unwrap_or_default(),
        // Tauri resource dir (installed): resources/ui/dist
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("resources/ui/dist")))
            .unwrap_or_default(),
    ];
    for c in &candidates {
        if c.exists() {
            return c.clone();
        }
    }
    // No UI dist found anywhere — this is the real problem worth warning about.
    log::warn!(
        "UI dist directory not found in any candidate location. \
         The admin UI will return 404s. Build it with `npm run build:ui`."
    );
    // Fallback — let ServeDir handle the 404s.
    std::path::PathBuf::from("../ui/dist")
}

/// Run the HTTP server on the specified port (or find a free port).
///
/// If `port_tx` is provided, the actual bound port is sent through it before
/// the server starts accepting connections. This lets callers (e.g. the Tauri
/// app) know the port and navigate the WebView to `http://127.0.0.1:{port}/`.
pub async fn run_http_server(
    port: Option<u16>,
    port_tx: Option<tokio::sync::oneshot::Sender<u16>>,
    ui_dist: Option<std::path::PathBuf>,
    diagnostics: Option<Arc<Diagnostics>>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    run_http_server_with_shutdown(port, port_tx, ui_dist, diagnostics, None, None).await
}

/// Like `run_http_server` but accepts an optional shutdown signal and
/// an optional shared `ToolRegistry`.
///
/// When the `shutdown_rx` future completes, the server gracefully shuts down
/// (in addition to the Ctrl+C handler). This is used by the Tauri app to
/// stop the HTTP server when the window is closed.
///
/// If `tool_registry` is provided, the HTTP server shares the same registry
/// as the daemon's TCP/stdio sessions — this is critical for the per-serial
/// mutex to work across REST API and MCP tool calls. If not provided, a new
/// registry is created (backward compatibility for standalone HTTP mode).
pub async fn run_http_server_with_shutdown(
    port: Option<u16>,
    port_tx: Option<tokio::sync::oneshot::Sender<u16>>,
    ui_dist: Option<std::path::PathBuf>,
    diagnostics: Option<Arc<Diagnostics>>,
    shutdown_rx: Option<tokio::sync::oneshot::Receiver<()>>,
    tool_registry: Option<Arc<ToolRegistry>>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let diagnostics = diagnostics.unwrap_or_else(|| {
        Diagnostics::try_global()
            .unwrap_or_else(|| Diagnostics::init_logger("android-ui-mcp-server"))
    });

    let (layer, io) = socketioxide::SocketIo::builder()
        .ping_interval(std::time::Duration::from_secs(25))
        .ping_timeout(std::time::Duration::from_secs(60))
        .build_layer();

    log::info!("Socket.IO server configured: ping_interval=25s, ping_timeout=60s");

    // Set up socket.io event handlers with detailed logging
    let emulator_cache = EmulatorCache::new();
    let emulator_cache_for_socket = emulator_cache.clone();
    io.ns("/", async move |socket: SocketRef| {
        let socket_id = socket.id;
        let transport = socket.transport_type();
        log::info!("[SOCKET] Client connected: id={socket_id:?} transport={transport:?}");

        // On connect, immediately push the current cached emulator list so the
        // client doesn't need to poll or wait for the next refresh tick.
        // socket.emit() is synchronous in socketioxide 0.18 — no .await needed.
        {
            let (avds, error) = emulator_cache_for_socket.snapshot().await;
            let payload = serde_json::json!({
                "success": error.is_none(),
                "avds": avds,
                "error": error,
            });
            let _ = socket.emit("emulators-update", &payload);
        }

        socket.on_disconnect(async |s: SocketRef| {
            log::warn!(
                "[SOCKET] Client disconnected: id={:?} reason=client-closed",
                s.id
            );
        });
    });

    // Start broadcasting diagnostic snapshots and consuming captured logs.
    diagnostics.start(io.clone());

    // Start the emulator list broadcaster (pub/sub push instead of polling).
    crate::emulator::spawn_emulator_broadcaster(io.clone(), emulator_cache.clone());

    let state = AppState {
        socket_io: io,
        scrcpy: Arc::new(ScrcpySessionManager::new()),
        diagnostics,
        tool_registry: tool_registry.unwrap_or_else(|| Arc::new(ToolRegistry::new())),
        emulators: emulator_cache,
        start_time: std::time::Instant::now(),
    };

    // Restrict CORS to localhost origins only. This prevents arbitrary web pages
    // from making cross-origin requests to the admin UI server.
    let cors = CorsLayer::new()
        .allow_origin(AllowOrigin::predicate(|origin, _| {
            let Ok(origin) = origin.to_str() else {
                return false;
            };
            // Parse the origin to extract the host portion and verify it is
            // exactly "localhost" or "127.0.0.1" (with optional port).
            // Using starts_with would allow bypasses like "http://localhost.evil.com".
            origin
                .strip_prefix("http://")
                .or_else(|| origin.strip_prefix("https://"))
                .map_or_else(
                    || origin.starts_with("tauri://"),
                    |rest| {
                        // Handle IPv6 bracket notation: [::1]:port → extract [::1]
                        let host = rest.strip_prefix('[').map_or_else(
                            || rest.split(['/', ':']).next().unwrap_or(""),
                            |rest| rest.split(']').next().unwrap_or(""),
                        );
                        host == "localhost" || host == "127.0.0.1" || host == "::1"
                    },
                )
        }))
        .allow_methods([
            axum::http::Method::GET,
            axum::http::Method::POST,
            axum::http::Method::DELETE,
            axum::http::Method::OPTIONS,
        ])
        .allow_headers([
            axum::http::header::CONTENT_TYPE,
            axum::http::header::AUTHORIZATION,
            axum::http::header::ACCEPT,
        ]);

    // Compress responses (gzip + brotli) for static UI files and API responses.
    let compression = CompressionLayer::new()
        .gzip(true)
        .br(true)
        .quality(tower_http::CompressionLevel::Default);

    let app = Router::new()
        // REST API routes
        .route("/bootstrap", get(crate::http::routes::bootstrap))
        .route("/status", get(crate::http::routes::status))
        .route("/health", get(crate::http::routes::health))
        .route("/readme", get(crate::http::routes::readme))
        .route(
            "/wizard/transport",
            post(crate::http::routes::wizard_transport),
        )
        .route(
            "/wizard/pairing-method",
            post(crate::http::routes::wizard_pairing_method),
        )
        .route(
            "/wizard/pair-manual",
            post(crate::http::routes::wizard_pair_manual),
        )
        .route("/wizard/connect", post(crate::http::routes::wizard_connect))
        .route(
            "/wizard/usb-connect",
            post(crate::http::routes::wizard_usb_connect),
        )
        .route("/wizard/reset", post(crate::http::routes::wizard_reset))
        .route("/control/stop", post(crate::http::routes::control_stop))
        .route(
            "/control/restart",
            post(crate::http::routes::control_restart),
        )
        .route(
            "/control/download-adb",
            post(crate::http::routes::control_download_adb),
        )
        .route(
            "/control/shutdown",
            post(crate::http::routes::control_shutdown),
        )
        .route(
            "/control/log/clear",
            post(crate::http::routes::control_log_clear),
        )
        .route(
            "/control/session/disconnect",
            post(crate::http::routes::control_session_disconnect),
        )
        .route(
            "/control/session/reconnect",
            post(crate::http::routes::control_session_reconnect),
        )
        .route(
            "/control/session/kill",
            post(crate::http::routes::control_session_kill),
        )
        .route(
            "/control/session/kill-no-reconnect",
            post(crate::http::routes::control_session_kill_no_reconnect),
        )
        .route(
            "/control/session/quick-reconnect",
            post(crate::http::routes::control_session_quick_reconnect),
        )
        .route(
            "/control/session/reconnect-endpoint",
            post(crate::http::routes::control_session_reconnect_endpoint),
        )
        .route(
            "/control/agent/disconnect",
            post(crate::http::routes::control_agent_disconnect),
        )
        .route("/setup/detect", get(crate::http::routes::setup_detect))
        .route("/setup/apply", post(crate::http::routes::setup_apply))
        .route(
            "/emulators",
            get(crate::http::routes::list_emulators).post(crate::http::routes::create_emulator),
        )
        .route(
            "/emulators/refresh",
            post(crate::http::routes::refresh_emulators),
        )
        .route(
            "/emulators/{name}/start",
            post(crate::http::routes::start_emulator),
        )
        .route(
            "/emulators/{name}/stop",
            post(crate::http::routes::stop_emulator),
        )
        .route(
            "/emulators/{name}/rename",
            post(crate::http::routes::rename_emulator),
        )
        .route(
            "/emulators/{name}",
            delete(crate::http::routes::delete_emulator),
        )
        .route(
            "/emulators/images",
            get(crate::http::routes::list_images).post(crate::http::routes::install_image),
        )
        .route("/emulators/devices", get(crate::http::routes::list_devices))
        .route("/tools", get(crate::http::routes::list_tools))
        .route("/tools/{name}/docs", get(crate::http::routes::tool_docs))
        .route("/live-preview", get(crate::http::routes::live_preview_ws))
        // State must be applied before fallback_service so that route handlers
        // receive their AppState and the fallback (ServeDir) is stateless.
        .with_state(state)
        // Static UI files — search common locations since CWD varies.
        // IMPORTANT: fallback_service MUST be added BEFORE .layer() calls.
        // If it is added after, the Socket.IO layer will not wrap the fallback,
        // and requests to /socket.io/ will bypass the Socket.IO handler and
        // fall through to ServeDir (returning 404).
        .fallback_service(
            ServeDir::new(find_ui_dist(ui_dist.as_deref())).append_index_html_on_directories(true),
        )
        // Socket.IO layer — must wrap the entire router (routes + fallback)
        // so it can intercept /socket.io/ requests before ServeDir handles them.
        .layer(layer)
        // Compression (gzip + brotli) for responses
        .layer(compression)
        // CORS
        .layer(cors);

    // Bind the TCP listener first, then extract the actual port.
    // This avoids a race condition where another process could grab the port
    // between finding a free port and binding axum to it.
    let listener = if let Some(p) = port {
        tokio::net::TcpListener::bind(format!("127.0.0.1:{p}")).await?
    } else {
        tokio::net::TcpListener::bind("127.0.0.1:0").await?
    };
    let actual_port = listener.local_addr()?.port();
    log::info!("HTTP server listening on http://127.0.0.1:{actual_port}");

    // Send the bound port to the caller (e.g. Tauri app) so it can navigate
    // the WebView to the correct URL. Ignored if the receiver was dropped.
    if let Some(tx) = port_tx {
        let _ = tx.send(actual_port);
    }

    // Write the dashboard port to a temp file so external launchers can
    // discover and connect to the admin UI.
    write_dashboard_port_file(actual_port);

    // Set up a shutdown signal handler that cleans up the port file.
    let port_file_path = std::env::temp_dir().join("android-ui-mcp-server.dashboard-port");

    axum::serve(listener, app)
        .with_graceful_shutdown(async move {
            // Wait for Ctrl+C, process termination, OR an external shutdown signal
            // (e.g. Tauri window close).
            let ctrl_c = tokio::signal::ctrl_c();
            tokio::pin!(ctrl_c);
            if let Some(rx) = shutdown_rx {
                tokio::select! {
                    _ = ctrl_c => {
                        log::info!("Ctrl+C received, cleaning up…");
                    }
                    _ = rx => {
                        log::info!("Shutdown signal received from Tauri, cleaning up…");
                    }
                }
            } else {
                let _ = ctrl_c.await;
                log::info!("Shutdown signal received, cleaning up…");
            }
            // Remove the dashboard port file
            if port_file_path.exists() {
                if let Err(e) = std::fs::remove_file(&port_file_path) {
                    log::warn!("Could not remove dashboard port file: {e}");
                } else {
                    log::debug!("Removed dashboard port file.");
                }
            }
        })
        .await?;

    Ok(())
}

/// Write the HTTP port to the dashboard port file in the system temp dir.
/// External tools (e.g. browser launcher fallback) can read this file to
/// discover which port the admin UI is served on.
fn write_dashboard_port_file(port: u16) {
    let tmp = std::env::temp_dir();
    let port_file = tmp.join("android-ui-mcp-server.dashboard-port");
    if let Err(e) = std::fs::write(&port_file, port.to_string()) {
        log::warn!(
            "Could not write dashboard port file \"{}\": {e}",
            port_file.display()
        );
    } else {
        log::debug!(
            "Dashboard port file written: {} → {port}",
            port_file.display()
        );
    }
}
