//! Android UI MCP Server — Tauri application library.
//!
//! The Tauri app is a **GUI dashboard viewer**. On startup it:
//!
//! 1. Acquires a single-instance lock (only one dashboard window).
//! 2. Checks if a daemon is already running (dashboard port file + TCP probe).
//! 3. If a daemon is running → navigates the WebView to the existing HTTP
//!    server (pure viewer mode, zero overhead).
//! 4. If no daemon is running → starts the daemon (HTTP server + TCP MCP
//!    listener) in-process via `run_daemon_no_stdio`, then navigates to it.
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

use tauri::Manager;

/// Read the dashboard port from the port file in the system temp dir.
fn read_dashboard_port() -> Option<u16> {
    let path = std::env::temp_dir().join("android-ui-mcp-server.dashboard-port");
    let content = std::fs::read_to_string(&path).ok()?;
    content.trim().parse::<u16>().ok()
}

/// Probe whether a daemon HTTP server is listening on the given port.
async fn daemon_alive(port: u16) -> bool {
    let connect = tokio::net::TcpStream::connect(("127.0.0.1", port));
    tokio::time::timeout(std::time::Duration::from_millis(500), connect)
        .await
        .is_ok_and(|r| r.is_ok())
}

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

            // Show a loading page immediately.
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.eval(loading_page_js());
            }

            // Create a shutdown channel so we can stop the daemon when
            // the Tauri window is closed (prevents orphaned processes).
            let (shutdown_tx, shutdown_rx) = tokio::sync::oneshot::channel::<()>();

            // Resolve the UI dist directory from Tauri's resource path.
            let ui_dist = app
                .path()
                .resource_dir()
                .ok()
                .map(|d| d.join("ui/dist"));

            // When the main window is closed, signal the daemon to shut down.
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

            // Check for an existing daemon and navigate to it, or start a new one.
            if let Some(window) = app.get_webview_window("main") {
                tauri::async_runtime::spawn(async move {
                    // Step 1: Check if a daemon is already running.
                    if let Some(existing_port) = read_dashboard_port() {
                        if daemon_alive(existing_port).await {
                            // Daemon is alive — navigate to it (pure viewer mode).
                            let url = format!("http://127.0.0.1:{existing_port}/");
                            log::info!("Existing daemon found on port {existing_port}, navigating (viewer mode)");
                            let _ = window.eval(format!(
                                "window.location.replace({url:?});"
                            ));
                            return;
                        }
                        log::warn!("Stale dashboard port file (port {existing_port}), starting new daemon");
                    }

                    // Step 2: No daemon running — start one (HTTP + TCP listener).
                    let (port_tx, port_rx) = tokio::sync::oneshot::channel::<u16>();

                    log::info!("No daemon running, starting daemon (HTTP + TCP MCP listener)...");
                    tauri::async_runtime::spawn(async move {
                        if let Err(e) = mcp_server::run_daemon_no_stdio(
                            Some(port_tx),
                            ui_dist,
                            Some(shutdown_rx),
                        )
                        .await
                        {
                            log::error!("Daemon error: {e}");
                        }
                    });

                    // Wait for the HTTP server to bind, then navigate.
                    match tokio::time::timeout(
                        std::time::Duration::from_secs(120),
                        port_rx,
                    )
                    .await
                    {
                        Ok(Ok(port)) => {
                            let url = format!("http://127.0.0.1:{port}/");
                            log::info!("Daemon ready, navigating window to {url}");
                            if let Err(e) = window.eval(format!(
                                "window.location.replace({url:?});"
                            )) {
                                log::error!("Failed to navigate window: {e}");
                            }
                        }
                        Ok(Err(_)) => {
                            log::error!("Daemon port sender dropped before port was sent");
                            let _ = window.eval(error_page_js(
                                "The MCP server did not start",
                                "The HTTP server failed to bind. Close this window and try launching Android UI MCP Server again.",
                            ));
                        }
                        Err(_) => {
                            log::error!("Timeout waiting for daemon to bind (120s)");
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
        r#"document.open();document.write(`<!DOCTYPE html><html><head><meta charset="utf-8"><title>Android UI MCP Server</title><style>*{{margin:0;padding:0;box-sizing:border-box}}body{{background:#0b1220;color:#e0e6ed;font-family:-apple-system,BlinkMacSystemFont,'Segoe UI',Roboto,sans-serif;display:flex;flex-direction:column;align-items:center;justify-content:center;height:100vh;gap:20px}}.logo{{font-size:24px;font-weight:600;color:#ef4444}}.title{{font-size:18px;font-weight:600}}.message{{font-size:14px;color:#94a3b8;max-width:450px;text-align:center;line-height:1.5}}</style></head><body><div class="logo">Android UI MCP Server</div><div class="title">{title}</div><div class="message">{message}</div></body></html>`);document.close();"#
    )
}
