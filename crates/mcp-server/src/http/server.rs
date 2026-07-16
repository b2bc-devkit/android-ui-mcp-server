//! HTTP server — axum + socketioxide for the admin dashboard.
//!
//! Replaces the HTTP server in `src/index.ts` (6 036 lines). Serves:
//! - Static React UI from `ui/dist/`
//! - REST API endpoints (/bootstrap, /wizard/*, /control/*, /setup/*, /emulators/*)
//! - Socket.IO server (diagnostic-snapshot, diagnostic-log events)
//! - WebSocket endpoint for live preview (/live-preview?serial=...)

use crate::diagnostics::Diagnostics;
use crate::scrcpy::ScrcpySessionManager;
use crate::tools::registry::ToolRegistry;
use axum::{
    routing::{delete, get, post},
    Router,
};
use socketioxide::{extract::SocketRef, SocketIo};
use std::sync::Arc;
use tower_http::cors::{AllowOrigin, CorsLayer};
use tower_http::services::ServeDir;

/// Shared application state for HTTP handlers.
#[derive(Clone)]
pub struct AppState {
    pub socket_io: SocketIo,
    pub scrcpy: Arc<ScrcpySessionManager>,
    pub diagnostics: Arc<Diagnostics>,
    pub tool_registry: Arc<ToolRegistry>,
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
        log::warn!("Explicit UI dist path does not exist: {}", p.display());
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
    let diagnostics = diagnostics.unwrap_or_else(|| {
        Diagnostics::try_global()
            .unwrap_or_else(|| Diagnostics::init_logger("android-ui-mcp-server"))
    });

    let (layer, io) = SocketIo::new_layer();

    // Set up socket.io event handlers
    io.ns("/", async |socket: SocketRef| {
        log::info!("Socket.IO client connected: {:?}", socket.id);
        socket.on_disconnect(async |s: SocketRef| {
            log::info!("Socket.IO client disconnected: {:?}", s.id);
        });
    });

    // Start broadcasting diagnostic snapshots and consuming captured logs.
    diagnostics.start(io.clone());

    let state = AppState {
        socket_io: io,
        scrcpy: Arc::new(ScrcpySessionManager::new()),
        diagnostics,
        tool_registry: Arc::new(ToolRegistry::new()),
    };

    // Restrict CORS to localhost origins only. This prevents arbitrary web pages
    // from making cross-origin requests to the admin UI server.
    let cors = CorsLayer::new().allow_origin(AllowOrigin::predicate(|origin, _| {
        let Ok(origin) = origin.to_str() else {
            return false;
        };
        origin.starts_with("http://localhost")
            || origin.starts_with("http://127.0.0.1")
            || origin.starts_with("https://localhost")
            || origin.starts_with("https://127.0.0.1")
            || origin.starts_with("tauri://")
    }));

    let app = Router::new()
        // REST API routes
        .route("/bootstrap", get(crate::http::routes::bootstrap))
        .route("/status", get(crate::http::routes::status))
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
        .route("/tools/{name}/docs", get(crate::http::routes::tool_docs))
        .route("/live-preview", get(crate::http::routes::live_preview_ws))
        // Socket.IO layer
        .layer(layer)
        // CORS
        .layer(cors)
        // State must be applied before fallback_service
        .with_state(state)
        // Static UI files — search common locations since CWD varies.
        .fallback_service(ServeDir::new(find_ui_dist(ui_dist.as_deref())).append_index_html_on_directories(true));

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

    axum::serve(listener, app).await?;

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
        log::debug!("Dashboard port file written: {} → {port}", port_file.display());
    }
}
