//! Android UI MCP Server — Tauri application library.
//!
//! Replaces `electron/launcher.cjs`. The Tauri app:
//! 1. Acquires a single-instance lock (replaces Electron's `requestSingleInstanceLock`)
//! 2. Starts the MCP server (stdio transport) in a background task
//! 3. Starts the HTTP server (axum + socketioxide) in a background task
//! 4. Opens a WebView window pointing at the HTTP server
//!
//! The React UI is served by the embedded HTTP server (axum's ServeDir),
//! NOT by Tauri's built-in frontend dist — this allows the UI to communicate
//! with the backend via fetch() and socket.io exactly as before.

#![deny(
    clippy::pedantic,
    clippy::perf,
    clippy::complexity,
    clippy::correctness,
    clippy::suspicious,
    clippy::style,
    clippy::nursery,
    warnings
)]
#![allow(
    clippy::module_name_repetitions,
    clippy::must_use_candidate,
    clippy::missing_errors_doc,
    clippy::missing_panics_doc,
    clippy::doc_markdown,
    clippy::similar_names,
    clippy::needless_pass_by_value,
    clippy::future_not_send
)]

// mcp_server::run_server is NOT used here — the Tauri app is the GUI dashboard,
// not an MCP stdio server. AI clients spawn the `android-mcp-server` binary directly.
use tauri::Manager;

pub fn run() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            // Focus existing window when a second instance tries to launch
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_shell::init())
        .setup(|app| {
            log::info!("Android UI MCP Server (Tauri) starting...");

            // The Tauri app is the GUI dashboard, NOT an MCP stdio server.
            // AI clients spawn the `android-mcp-server` binary directly (from
            // the mcp-server crate) for stdio transport — the Tauri app is
            // never spawned by AI clients and has no stdio connection to them.
            // Starting run_server() here would block on stdin::read_line forever.

            // Start HTTP server in background — serves the admin UI + REST API.
            // The window will be navigated to this server once it's ready.
            tauri::async_runtime::spawn(async move {
                if let Err(e) = mcp_server::http::run_http_server(None).await {
                    log::error!("HTTP server error: {e}");
                }
            });

            // The window loads from frontendDist (tauri.conf.json) for now.
            // In production, we'd wait for the HTTP server to be ready, then
            // navigate the window to http://127.0.0.1:{port}/.
            // TODO: coordinate port between HTTP server and window URL.
            if let Some(window) = app.get_webview_window("main") {
                log::info!("Dashboard window opened: {:?}", window.label());
            }

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running Tauri application");
}
