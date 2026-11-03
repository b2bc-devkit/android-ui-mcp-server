//! Native Tauri host for the Android UI MCP Server.

#[global_allocator]
static GLOBAL_ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

mod commands;
#[cfg(not(target_os = "windows"))]
mod e2e_bridge;
mod embedded;

use commands::{
    AppRuntime, get_adb_runtime, get_bootstrap, get_live_preview_options, get_snapshot,
    inject_app_switch, inject_back, inject_home, inject_power, inject_screenshot, inject_touch,
    inject_volume_down, inject_volume_up, list_tools, request_app_shutdown, rotate_device,
    screen_off, screen_on, set_live_preview_options, start_live_preview, stop_live_preview,
    subscribe_ui_events, ui_command,
};
use tauri::{
    Listener, Manager, WindowEvent,
    menu::{MenuBuilder, MenuItemBuilder, PredefinedMenuItem},
    tray::{MouseButton, TrayIconBuilder, TrayIconEvent},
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

const MAIN_WINDOW_LABEL: &str = "main";

/// Serializes `show_main_window` — a tray click and a second-instance
/// launch can fire within the same millisecond; without a guard both could
/// observe "no window" and race to create the WebView twice.
static SHOW_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
const E2E_CDP_PORT_ENV: &str = "ANDROID_MCP_E2E_CDP_PORT";

/// Main window config from `tauri.conf.json` (the window has `"create": false`
/// so Tauri's internal setup does not build it — we do, on demand).
fn main_window_config(app: &tauri::AppHandle) -> tauri::utils::config::WindowConfig {
    app.config()
        .app
        .windows
        .first()
        .cloned()
        .expect("main window config missing from tauri.conf.json")
}

/// Build the main WebView window and attach the close-to-tray handler.
/// Creating the WebView is the most expensive part of startup (it loads the
/// whole React bundle), so in normal operation this is deferred until the
/// user first asks to see the window.
fn create_main_window(
    app: &tauri::AppHandle,
    window_cfg: &tauri::utils::config::WindowConfig,
) -> tauri::Result<tauri::WebviewWindow> {
    log::trace!("[app::create_main_window] entered");
    let window = tauri::WebviewWindowBuilder::from_config(app, window_cfg)?.build()?;
    let app_handle = app.clone();
    window.on_window_event(move |event| {
        if let WindowEvent::CloseRequested { api, .. } = event
            && !app_handle.state::<AppRuntime>().is_shutting_down()
        {
            log::info!("[APP] window close requested → hiding to tray");
            api.prevent_close();
            if let Some(window) = app_handle.get_webview_window(MAIN_WINDOW_LABEL) {
                let _ = window.hide();
            }
        }
    });
    log::debug!("[app::create_main_window] main window created");
    Ok(window)
}

fn show_main_window(app: &tauri::AppHandle) {
    log::trace!("[app::show_main_window] entered");
    let _guard = SHOW_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let window = if let Some(window) = app.get_webview_window(MAIN_WINDOW_LABEL) {
        window
    } else {
        log::info!("[app::show_main_window] main window not created yet — building it");
        match create_main_window(app, &main_window_config(app)) {
            Ok(window) => window,
            Err(error) => {
                log::error!("[app::show_main_window] failed to create main window: {error}");
                return;
            }
        }
    };
    let _ = window.show();
    let _ = window.unminimize();
    // Always restore maximized — a window hidden to tray while unmaximized
    // should still come back full-size when the user opens it again.
    let _ = window.maximize();
    let _ = window.set_focus();
    log::debug!("[app::show_main_window] window shown maximized and focused");
}

/// Restart the MCP TCP listener. Called from the tray menu's "Restart MCP".
/// Active proxy connections are dropped when the old listener task returns;
/// proxies will reconnect via the discovery file (which is rewritten with the
/// new port + token by the new listener).
fn restart_mcp_host(app: &tauri::AppHandle) {
    log::trace!("[app::restart_mcp_host] entered");
    let runtime = app.state::<AppRuntime>().inner().clone();
    log::info!("Restarting MCP host (requested from tray menu)");
    // `stop_mcp_host` cancels the listener's CancellationToken and awaits the
    // task, so the new listener starts on a fresh lifecycle immediately after.
    tauri::async_runtime::spawn(async move {
        log::debug!("[app::restart_mcp_host] stopping old listener");
        runtime.stop_mcp_host().await;
        log::debug!("[app::restart_mcp_host] starting new listener");
        runtime.start_mcp_host().await;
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
        // Stop the per-device UiAutomator2 servers (force-stop the
        // instrumentation and release `adb forward` rules).
        runtime.stop_uiautomator_servers().await;
        log::info!("[APP] stopped event tasks + scrcpy + uiautomator sessions");
        // Stop the MCP listener: request_shutdown cancels its accept loop
        // immediately (CancellationToken) and stop_mcp_host awaits the task.
        log::debug!("[app::request_quit] stopping MCP host");
        runtime.stop_mcp_host().await;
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

    let mut tray = TrayIconBuilder::new()
        .tooltip("Android UI MCP Server")
        .menu(&menu)
        .show_menu_on_left_click(false);
    #[cfg(target_os = "macos")]
    {
        // Template icon: monochrome alpha mask of the app icon's robot.
        // `icon_as_template` lets macOS render it black-on-light /
        // white-on-dark to match the menu bar — the colored app icon has a
        // fully opaque navy background, which would render as a solid blob.
        let icon =
            tauri::image::Image::from_bytes(include_bytes!("../icons/tray-icon-template.png"))?;
        tray = tray.icon(icon).icon_as_template(true);
    }
    #[cfg(not(target_os = "macos"))]
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.on_menu_event(|app, event| match event.id().as_ref() {
        "show" => {
            log::trace!("[app] tray menu: show");
            show_main_window(app);
        }
        "hide" => {
            log::trace!("[app] tray menu: hide");
            if let Some(window) = app.get_webview_window(MAIN_WINDOW_LABEL) {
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

/// Runs the Tauri desktop application: builds the tray, installs the
/// single-instance guard, and starts the event loop (never returns).
///
/// # Panics
/// Panics when the Tauri application fails to build or run.
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_main_window(app);
        }))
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
            get_live_preview_options,
            set_live_preview_options,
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

            // Tray-only app: no Dock icon on macOS. Windows/Linux need nothing
            // extra — the window is simply never created until requested.
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            // The main window is created lazily by `show_main_window` (tray
            // "Show", tray left-click, or a second-instance launch) so a
            // tray-only start never pays for the WebView + React bundle.
            //
            // The e2e suite is the exception: when `ANDROID_MCP_E2E_CDP_PORT`
            // is set, the UI IPC surface is exposed for Playwright. How that
            // works is platform-dependent:
            //
            // * Windows (WebView2): the window is created at startup with
            //   `--remote-debugging-port` so Playwright attaches over CDP.
            //   wry's AdditionalBrowserArguments option overrides the
            //   WEBVIEW2_* env var, so this must go through the builder; the
            //   wry default `--disable-features` list is kept verbatim because
            //   setting additional args replaces it.
            // * macOS/Linux (WKWebView/WebKitGTK): no CDP equivalent exists,
            //   so the app serves the same invoke/Channel surface over a
            //   newline-JSON TCP socket (`e2e_bridge`) and Playwright drives
            //   its own Chromium page that proxies IPC through it.
            if let Ok(port) = std::env::var(E2E_CDP_PORT_ENV) {
                #[cfg(target_os = "windows")]
                {
                    log::warn!("[APP] E2E: enabling WebView2 remote debugging on port {port}");
                    let mut window_cfg = main_window_config(app.handle());
                    window_cfg.additional_browser_args = Some(format!(
                        "--remote-debugging-port={port} --remote-allow-origins=* \
                         --disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection"
                    ));
                    create_main_window(app.handle(), &window_cfg)?;
                }
                #[cfg(not(target_os = "windows"))]
                {
                    let port = port.parse::<u16>().unwrap_or_else(|_| {
                        panic!("{E2E_CDP_PORT_ENV} must be a TCP port, got {port:?}")
                    });
                    log::warn!("[APP] E2E: starting UI IPC bridge on port {port}");
                    let runtime = runtime.clone();
                    tauri::async_runtime::spawn(async move {
                        e2e_bridge::serve(runtime, port).await;
                    });
                }
            }

            build_tray_icon(app.handle())?;

            // The app launches straight into the system tray (no window is
            // created yet). Notify the user that the server is active —
            // otherwise a hidden start would look like the app failed to
            // launch.
            notify_started_in_tray(app.handle());

            log::info!("[APP] tray icon created, starting MCP host...");
            // The listener spawns inside a Tokio context (setup runs on the
            // main thread), so defer the start into an async-runtime task.
            tauri::async_runtime::spawn(async move { runtime.start_mcp_host().await });
            log::info!("[APP] setup complete");

            app.listen("frontend-error", |event| {
                log::error!("[APP] frontend-error: {}", event.payload());
            });

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running Tauri application");
}
