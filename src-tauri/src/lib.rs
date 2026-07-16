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
    clippy::future_not_send,
    linker_messages
)]

// mcp_server::run_server is NOT used here — the Tauri app is the GUI dashboard,
// not an MCP stdio server. AI clients spawn the `android-mcp-server` binary directly.
use tauri::Manager;

pub fn run() {
    mcp_server::diagnostics::Diagnostics::init_logger("android-ui-mcp-server");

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

            // Show a loading page immediately. The window initially loads from
            // frontendDist (tauri.conf.json), but we replace it with a simple
            // loading screen so the user sees "Starting the MCP server…"
            // instead of the React app trying to fetch /bootstrap from the
            // wrong origin (Tauri embedded server vs axum HTTP server).
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.eval(loading_page_js());
            }

            // Create a channel to receive the HTTP server's bound port.
            let (port_tx, port_rx) = tokio::sync::oneshot::channel::<u16>();

            // Create a shutdown channel so we can stop the HTTP server when
            // the Tauri window is closed (prevents orphaned processes).
            let (shutdown_tx, shutdown_rx) = tokio::sync::oneshot::channel::<()>();

            // Resolve the UI dist directory from Tauri's resource path.
            // In production, ui/dist is bundled as a Tauri resource.
            // In dev, it's at ../ui/dist relative to the CWD.
            let ui_dist = app
                .path()
                .resource_dir()
                .ok()
                .map(|d| d.join("ui/dist"));

            // Start HTTP server in background — serves the admin UI + REST API.
            tauri::async_runtime::spawn(async move {
                if let Err(e) = mcp_server::http::run_http_server_with_shutdown(
                    None,
                    Some(port_tx),
                    ui_dist,
                    None,
                    Some(shutdown_rx),
                )
                .await
                {
                    log::error!("HTTP server error: {e}");
                }
            });

            // When the main window is closed, signal the HTTP server to shut down.
            let shutdown_tx = std::sync::Mutex::new(Some(shutdown_tx));
            if let Some(window) = app.get_webview_window("main") {
                window.on_window_event(move |event| {
                    if matches!(event, tauri::WindowEvent::Destroyed) {
                        if let Ok(mut tx) = shutdown_tx.lock() {
                            if let Some(tx) = tx.take() {
                                let _ = tx.send(());
                            }
                        }
                    }
                });
            }

            // Wait for the HTTP server to bind, then navigate the window to it.
            // Timeout: 120s — the first launch after installation can be slow
            // because Windows Defender scans every file on first read.
            if let Some(window) = app.get_webview_window("main") {
                tauri::async_runtime::spawn(async move {
                    match tokio::time::timeout(
                        std::time::Duration::from_secs(120),
                        port_rx,
                    )
                    .await
                    {
                        Ok(Ok(port)) => {
                            let url = format!("http://127.0.0.1:{port}/");
                            log::info!("HTTP server ready, navigating window to {url}");
                            if let Err(e) = window.eval(format!(
                                "window.location.replace({url:?});"
                            )) {
                                log::error!("Failed to navigate window: {e}");
                            }
                        }
                        Ok(Err(_)) => {
                            log::error!("HTTP server port sender dropped before port was sent");
                            let _ = window.eval(error_page_js(
                                "The MCP server did not start",
                                "The HTTP server failed to bind. Close this window and try launching Android UI MCP Server again.",
                            ));
                        }
                        Err(_) => {
                            log::error!("Timeout waiting for HTTP server to bind (120s)");
                            let _ = window.eval(error_page_js(
                                "The MCP server did not start",
                                "Timed out waiting for the server to report its dashboard port. Close this window and try launching Android UI MCP Server again.",
                            ));
                        }
                    }
                });
            }

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running Tauri application");
}

/// JavaScript that replaces the current page with a dark-themed loading screen.
/// Called via `window.eval()` immediately after the window opens.
fn loading_page_js() -> String {
    r#"document.open();document.write(`<!DOCTYPE html><html><head><meta charset="utf-8"><title>Android UI MCP Server</title><style>*{margin:0;padding:0;box-sizing:border-box}body{background:#0b1220;color:#e0e6ed;font-family:-apple-system,BlinkMacSystemFont,'Segoe UI',Roboto,sans-serif;display:flex;flex-direction:column;align-items:center;justify-content:center;height:100vh;gap:24px}.logo{font-size:24px;font-weight:600;color:#22c55e}.spinner{width:40px;height:40px;border:3px solid #1e293b;border-top-color:#22c55e;border-radius:50%;animation:spin 1s linear infinite}.message{font-size:14px;color:#94a3b8;max-width:400px;text-align:center}@keyframes spin{to{transform:rotate(360deg)}}</style></head><body><div class="logo">Android UI MCP Server</div><div class="spinner"></div><div class="message">Starting the MCP server…<br>The first launch after installation may take a minute.</div></body></html>`);document.close();"#
        .to_string()
}

/// JavaScript that replaces the current page with a dark-themed error screen.
fn error_page_js(title: &str, message: &str) -> String {
    format!(
        r#"document.open();document.write(`<!DOCTYPE html><html><head><meta charset="utf-8"><title>Android UI MCP Server</title><style>*{{margin:0;padding:0;box-sizing:border-box}}body{{background:#0b1220;color:#e0e6ed;font-family:-apple-system,BlinkMacSystemFont,'Segoe UI',Roboto,sans-serif;display:flex;flex-direction:column;align-items:center;justify-content:center;height:100vh;gap:20px}}.logo{{font-size:24px;font-weight:600;color:#ef4444}}.title{{font-size:18px;font-weight:600}}.message{{font-size:14px;color:#94a3b8;max-width:450px;text-align:center;line-height:1.5}}</style></head><body><div class="logo">Android UI MCP Server</div><div class="title">{title}</div><div class="message">{message}</div></body></html>`);document.close();"#,
        title = title.replace('`', "\\`"),
        message = message.replace('`', "\\`"),
    )
}
