//! Native Tauri host for the Android UI MCP Server.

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

mod commands;
mod embedded;

use commands::{
    check_for_updates, get_adb_runtime, get_bootstrap, get_snapshot, inject_app_switch,
    inject_back, inject_home, inject_power, inject_screenshot, inject_touch, inject_volume_down,
    inject_volume_up, install_update, list_tools, request_app_shutdown, rotate_device, screen_off,
    screen_on, start_live_preview, stop_live_preview, subscribe_ui_events, ui_command, AppRuntime,
};
use tauri::{
    menu::{MenuBuilder, MenuItemBuilder, PredefinedMenuItem},
    tray::{MouseButton, TrayIconBuilder, TrayIconEvent},
    Listener, Manager, WindowEvent,
};
use tauri_plugin_notification::NotificationExt;

/// Show a system notification informing the user that the app started
/// minimized to the system tray. Best-effort: failures (e.g. missing
/// AppUserModelID on unpackaged Windows builds) are only logged.
fn notify_started_in_tray(app: &tauri::AppHandle) {
    log::trace!("[app::notify_started_in_tray] entered");
    let result = app
        .notification()
        .builder()
        .title("Android UI MCP Server")
        .body("The server is active and running in the system tray.")
        .show();
    match result {
        Ok(()) => log::debug!("[app::notify_started_in_tray] notification shown"),
        Err(error) => log::warn!("[app::notify_started_in_tray] failed: {error}"),
    }
}

fn show_main_window(app: &tauri::AppHandle) {
    log::trace!("[app::show_main_window] entered");
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
        log::debug!("[app::show_main_window] window shown and focused");
    } else {
        log::warn!("[app::show_main_window] main window not found");
    }
}

fn start_mcp_host(runtime: AppRuntime) {
    log::trace!("[app::start_mcp_host] entered");
    let registry = runtime.registry.clone();
    let diagnostics = runtime.diagnostics.clone();
    let lifecycle = runtime.lifecycle;
    // Generate authenticated discovery metadata so `android-mcp-proxy` can
    // securely bridge stdio ↔ TCP. The port is filled in by the listener
    // after it binds.
    let auth = mcp_server::daemon::generate_host_auth();
    log::info!(
        "[MCP] starting TCP listener ({} tools registered)",
        registry.tool_count()
    );
    tauri::async_runtime::spawn(async move {
        if let Err(error) = mcp_server::daemon::run_mcp_tcp_listener(
            registry,
            diagnostics,
            lifecycle,
            None,
            Some(auth),
        )
        .await
        {
            log::error!("[MCP] listener stopped: {error:#}");
        }
        log::trace!("[app::start_mcp_host] listener task exited");
    });
}

/// Restart the MCP TCP listener. Called from the tray menu's "Restart MCP".
/// Active proxy connections are dropped when the old listener task returns;
/// proxies will reconnect via the discovery file (which is rewritten with the
/// new port + token by the new listener).
fn restart_mcp_host(app: &tauri::AppHandle) {
    log::trace!("[app::restart_mcp_host] entered");
    let runtime = app.state::<AppRuntime>().inner().clone();
    log::info!("Restarting MCP host (requested from tray menu)");
    // Request the old listener to stop accepting; it will remove the port +
    // discovery files on return.
    runtime.lifecycle.request_shutdown();
    // Spawn a new listener with a fresh auth token. A short delay lets the
    // old listener clean up before the new one binds.
    let runtime_for_spawn = runtime;
    tauri::async_runtime::spawn(async move {
        log::debug!("[app::restart_mcp_host] waiting 250ms for old listener to clean up");
        tokio::time::sleep(std::time::Duration::from_millis(250)).await;
        log::debug!("[app::restart_mcp_host] starting new listener");
        start_mcp_host(runtime_for_spawn);
    });
}

fn request_quit(app: &tauri::AppHandle) {
    log::trace!("[app::request_quit] entered");
    let runtime = app.state::<AppRuntime>().inner().clone();
    if !runtime.request_shutdown() {
        log::warn!("[APP] quit requested but already shutting down — ignoring");
        return;
    }
    log::info!("[APP] quit requested → coordinated shutdown starting");
    runtime.lifecycle.request_shutdown();
    let app_handle = app.clone();
    tauri::async_runtime::spawn(async move {
        log::debug!("[app::request_quit] stopping event tasks");
        // Stop UI event forwarders and live preview readers.
        runtime.stop_event_tasks().await;
        log::debug!("[app::request_quit] stopping scrcpy sessions");
        // Stop all active scrcpy sessions (closes ADB reverse tunnels and
        // the on-device scrcpy server process). We do NOT kill the global
        // ADB server — only resources this app started.
        runtime.stop_scrcpy_sessions().await;
        log::info!("[APP] stopped event tasks + scrcpy sessions");
        // Give the MCP listener a moment to drain active calls before we
        // remove the discovery file. The listener observes
        // `lifecycle.request_shutdown()` and stops accepting new connections.
        log::debug!("[app::request_quit] waiting 250ms for listener drain");
        tokio::time::sleep(std::time::Duration::from_millis(250)).await;
        mcp_server::daemon::remove_discovery_file();
        log::info!("[APP] discovery file removed, exiting");
        app_handle.exit(0);
    });
}

/// Build the system tray icon with its context menu and event handlers.
/// Returns the `TrayIcon` so the caller can keep it alive for the app's
/// lifetime.
fn build_tray_icon(app: &tauri::AppHandle) -> tauri::Result<()> {
    log::trace!("[app::build_tray_icon] entered");
    let show = MenuItemBuilder::with_id("show", "Show").build(app)?;
    let hide = MenuItemBuilder::with_id("hide", "Hide").build(app)?;
    let mcp_status = MenuItemBuilder::with_id("mcp_status", "MCP: running").build(app)?;
    mcp_status.set_enabled(false).ok();
    let restart_mcp = MenuItemBuilder::with_id("restart_mcp", "Restart MCP").build(app)?;
    let quit = MenuItemBuilder::with_id("quit", "Quit").build(app)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let menu = MenuBuilder::new(app)
        .item(&show)
        .item(&hide)
        .item(&separator)
        .item(&mcp_status)
        .item(&restart_mcp)
        .item(&separator.clone())
        .item(&quit)
        .build()?;

    TrayIconBuilder::new()
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "show" => {
                log::trace!("[app] tray menu: show");
                show_main_window(app);
            }
            "hide" => {
                log::trace!("[app] tray menu: hide");
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.hide();
                }
            }
            "restart_mcp" => {
                log::trace!("[app] tray menu: restart MCP");
                restart_mcp_host(app);
            }
            "quit" => {
                log::trace!("[app] tray menu: quit");
                request_quit(app);
            }
            _ => {
                log::trace!("[app] tray menu: unknown item {:?}", event.id().as_ref());
            }
        })
        .on_tray_icon_event(|tray, event| {
            // Left-click shows/focuses the main window (right-click
            // opens the context menu, which is the default).
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: tauri::tray::MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(tray.app_handle());
            }
        })
        .build(app)?;
    log::debug!("[app::build_tray_icon] tray icon built");
    Ok(())
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_main_window(app);
        }))
        .plugin(
            tauri_plugin_updater::Builder::new()
                .target("aarch64-apple-darwin")
                .target("x86_64-apple-darwin")
                .target("x86_64-pc-windows-msvc")
                .build(),
        )
        .plugin(tauri_plugin_notification::init())
        .invoke_handler(tauri::generate_handler![
            get_bootstrap,
            get_snapshot,
            get_adb_runtime,
            list_tools,
            subscribe_ui_events,
            request_app_shutdown,
            ui_command,
            start_live_preview,
            stop_live_preview,
            inject_touch,
            inject_back,
            inject_home,
            inject_app_switch,
            inject_power,
            inject_volume_up,
            inject_volume_down,
            inject_screenshot,
            rotate_device,
            screen_on,
            screen_off,
            check_for_updates,
            install_update,
        ])
        .setup(move |app| {
            log::info!("Android UI MCP Server (native Tauri host) starting...");
            log::info!("[APP] version: {}", env!("CARGO_PKG_VERSION"));
            log::info!(
                "[APP] platform: {} {}",
                std::env::consts::OS,
                std::env::consts::ARCH
            );

            // Build the runtime with the app handle so commands can resolve
            // resource paths (docs, README) via the Tauri resource directory.
            let runtime = AppRuntime::new(app.handle().clone());
            app.manage(runtime.clone());

            build_tray_icon(app.handle())?;

            // The main window starts hidden (`"visible": false` in
            // tauri.conf.json) so the app launches straight into the system
            // tray. Notify the user that the server is active — otherwise a
            // hidden start would look like the app failed to launch.
            notify_started_in_tray(app.handle());

            if let Some(window) = app.get_webview_window("main") {
                let app_handle = app.handle().clone();
                window.on_window_event(move |event| {
                    if let WindowEvent::CloseRequested { api, .. } = event {
                        if !app_handle.state::<AppRuntime>().is_shutting_down() {
                            log::info!("[APP] window close requested → hiding to tray");
                            api.prevent_close();
                            if let Some(window) = app_handle.get_webview_window("main") {
                                let _ = window.hide();
                            }
                        }
                    }
                });
            }

            log::info!("[APP] tray icon created, starting MCP host...");
            start_mcp_host(runtime);
            log::info!("[APP] setup complete");

            app.listen("frontend-error", |event| {
                log::error!("[APP] frontend-error: {}", event.payload());
            });

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running Tauri application");
}
