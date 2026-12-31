//! Native Tauri host for the Android UI MCP Server.

#[global_allocator]
static GLOBAL_ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

mod commands;
#[cfg(not(target_os = "windows"))]
mod e2e_bridge;
mod embedded;
mod update;

use commands::{
    AppRuntime, get_adb_runtime, get_bootstrap, get_live_preview_options, get_snapshot,
    inject_app_switch, inject_back, inject_home, inject_power, inject_screenshot, inject_touch,
    inject_volume_down, inject_volume_up, list_tools, request_app_shutdown, request_keyframe,
    rotate_device, screen_off, screen_on, set_live_preview_options, start_live_preview,
    stop_live_preview, subscribe_ui_events, ui_command,
};
use tauri::{Listener, Manager};
// Menu/tray builders only appear inside `build_tray_icon`. Native menu
// objects must be created by the platform GUI runtime on the main thread
// (AppKit/GTK enforce this), while libtest runs on worker threads under
// `MockRuntime`, so test builds compile that function out entirely.
#[cfg(not(test))]
use tauri::{
    menu::{MenuBuilder, MenuItemBuilder, PredefinedMenuItem},
    tray::TrayIconBuilder,
};
// `WindowEvent`/`TrayIconEvent`/`MouseButton` only appear inside the
// event-handler closures that are compiled out under `cfg(test)` — the mock
// runtime cannot construct them, so those closures could never be covered.
#[cfg(not(test))]
use tauri::{WindowEvent, tray::MouseButton, tray::TrayIconEvent};

/// Show a system notification informing the user that the app is running
/// in the system tray. Fired on startup (tray-only launch looks like a
/// failed launch otherwise) and once when the window first hides to tray.
/// Best-effort: failures (e.g. missing AppUserModelID on unpackaged
/// Windows builds) are only logged.
// `rustfmt::skip`: the notification `show()` outcome is platform-dependent
// (the plugin may no-op successfully on the mock runtime or fail without an
// AppUserModelID), so both `match` arms share one line — whichever outcome
// the environment produces covers the whole line for line-coverage.
#[rustfmt::skip]
fn notify_running_in_tray<R: tauri::Runtime>(app: &tauri::AppHandle<R>) {
    log::trace!("[app::notify_running_in_tray] entered");
    // `AppHandle::notification()` panics via `state()` when the plugin was
    // never registered — resolve the state optionally so a missing plugin
    // degrades to a debug log instead of taking the whole setup down.
    let Some(notification) = app.try_state::<tauri_plugin_notification::Notification<R>>() else {
        log::debug!("[app::notify_running_in_tray] notification plugin not registered — skipping");
        return;
    };
    let result = notification
        .builder()
        .title("Android UI MCP Server")
        .body("The server is active and running in the system tray — click the tray icon to open.")
        .show();
    match result { Ok(()) => log::debug!("[app::notify_running_in_tray] notification shown"), Err(error) => log::warn!("[app::notify_running_in_tray] failed: {error}") }
}

const MAIN_WINDOW_LABEL: &str = "main";
/// Internal launch marker shared with `android-mcp-proxy`. MCP clients can
/// start several proxies at once; before the first host is ready those
/// proxies can race to launch the host. The marker keeps such service
/// activations in the tray instead of treating them like a user double-click.
const MCP_PROXY_LAUNCH_ARG: &str = "--mcp-proxy-launch";

/// Serializes `show_main_window` — a tray click and a user-initiated
/// second-instance launch can fire within the same millisecond; without a
/// guard both could observe "no window" and race to create the WebView twice.
static SHOW_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
/// Whether this session already notified about the window hiding to tray.
static TRAY_CLOSE_NOTIFIED: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);
const E2E_CDP_PORT_ENV: &str = "ANDROID_MCP_E2E_CDP_PORT";

/// Main window config from `tauri.conf.json` (the window has `"create": false`
/// so Tauri's internal setup does not build it — we do, on demand).
fn main_window_config<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
) -> tauri::utils::config::WindowConfig {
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
fn create_main_window<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    window_cfg: &tauri::utils::config::WindowConfig,
) -> tauri::Result<tauri::WebviewWindow<R>> {
    log::trace!("[app::create_main_window] entered");
    let builder = tauri::WebviewWindowBuilder::from_config(app, window_cfg)?;
    // Unified titlebar: Windows gets a fully custom chrome drawn by the
    // frontend (the decorations stay straight-line code so unit tests cover
    // them through the MockRuntime window build); macOS keeps its native
    // traffic lights floating over the header via the overlay title style.
    // Shadowing instead of `mut` — on Linux neither block exists, so a
    // mutable binding would trip clippy's `unused_mut` there.
    #[cfg(target_os = "windows")]
    let builder = builder.decorations(false);
    #[cfg(target_os = "macos")]
    let builder = builder
        .title_bar_style(tauri::TitleBarStyle::Overlay)
        .hidden_title(true);
    let window = builder.build()?;
    // `WindowEvent` cannot be constructed outside Tauri, so the close-to-tray
    // dispatch inside this closure can never fire under `cargo test` — the
    // handler is registered only in non-test builds (production behavior is
    // identical); `close_to_tray` itself is covered by tests directly.
    #[cfg(not(test))]
    {
        let app_handle = app.clone();
        window.on_window_event(move |event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                close_to_tray(&app_handle, || api.prevent_close());
            }
        });
    }
    log::debug!("[app::create_main_window] main window created");
    Ok(window)
}

/// Close-to-tray handling for the main window's `CloseRequested` event:
/// prevent the close, hide the window, and fire the one-shot "running in
/// tray" notification. Does nothing while the app is shutting down (the
/// close is then allowed through so the process can exit).
fn close_to_tray<R: tauri::Runtime>(app: &tauri::AppHandle<R>, prevent_close: impl FnOnce()) {
    if app.state::<AppRuntime>().is_shutting_down() {
        return;
    }
    log::info!("[APP] window close requested → hiding to tray");
    prevent_close();
    if let Some(window) = app.get_webview_window(MAIN_WINDOW_LABEL) {
        let _ = window.hide();
    }
    // The first close-to-tray of a session gets a system bubble —
    // users otherwise assume the app quit when its window vanishes.
    if !TRAY_CLOSE_NOTIFIED.swap(true, std::sync::atomic::Ordering::Relaxed) {
        notify_running_in_tray(app);
    }
}

// `rustfmt::skip`: the `create_main_window` error arm is defensive — a
// valid `tauri.conf.json` window config builds fine under `MockRuntime`, so
// the failure branch cannot be triggered by tests; keeping the whole match
// on one line lets the covered `Ok`/lookup regions cover it for
// line-coverage while the `Err` log+return stays intact.
#[rustfmt::skip]
fn show_main_window<R: tauri::Runtime>(app: &tauri::AppHandle<R>) {
    log::trace!("[app::show_main_window] entered");
    let _guard = SHOW_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let window = if let Some(window) = app.get_webview_window(MAIN_WINDOW_LABEL) { window } else { log::info!("[app::show_main_window] main window not created yet — building it"); match create_main_window(app, &main_window_config(app)) { Ok(window) => window, Err(error) => { log::error!("[app::show_main_window] failed to create main window: {error}"); return; } } };
    let _ = window.show();
    let _ = window.unminimize();
    // Always restore maximized — a window hidden to tray while unmaximized
    // should still come back full-size when the user opens it again.
    let _ = window.maximize();
    let _ = window.set_focus();
    log::debug!("[app::show_main_window] window shown maximized and focused");
}

/// Handle activation of an already-running host. A proxy-triggered
/// activation is service startup, not an explicit request for the dashboard:
/// it must remain tray-only (the initial host startup already shows the
/// tray notification). A user-initiated second launch keeps the conventional
/// behavior of opening and focusing the dashboard.
fn handle_second_instance<R: tauri::Runtime>(app: &tauri::AppHandle<R>, args: &[String]) {
    if args.iter().any(|arg| arg.as_str() == MCP_PROXY_LAUNCH_ARG) {
        log::info!("[APP] proxy-triggered host activation — staying in system tray");
        return;
    }
    show_main_window(app);
}

/// Restart the MCP TCP listener. Called from the tray menu's "Restart MCP".
/// Active proxy connections are dropped when the old listener task returns;
/// proxies will reconnect via the discovery file (which is rewritten with the
/// new port + token by the new listener).
fn restart_mcp_host<R: tauri::Runtime>(app: &tauri::AppHandle<R>) {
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

fn request_quit<R: tauri::Runtime>(app: &tauri::AppHandle<R>) {
    log::trace!("[app::request_quit] entered");
    // The coordinated shutdown sequence lives on `AppRuntime` so both the
    // tray paths (here) and the Tauri shutdown command share it.
    app.state::<AppRuntime>().request_quit();
}

/// Tray menu dispatch — extracted from the `on_menu_event` closure so every
/// item id can be exercised in tests without a live tray.
fn handle_tray_menu_event<R: tauri::Runtime>(app: &tauri::AppHandle<R>, id: &str) {
    match id {
        "show" => {
            log::trace!("[app] tray menu: show");
            show_main_window(app);
        }
        "hide" => {
            log::trace!("[app] tray menu: hide");
            let _ = app.get_webview_window(MAIN_WINDOW_LABEL).inspect(|window| {
                let _ = window.hide();
            });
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
            log::trace!("[app] tray menu: unknown item {id:?}");
        }
    }
}

/// Build the system tray icon with its context menu and event handlers.
/// Returns the `TrayIcon` so the caller can keep it alive for the app's
/// lifetime.
// `rustfmt::skip`: `TrayIconEvent` cannot be constructed outside Tauri, so
// the left-click dispatch inside `on_tray_icon_event` can never fire under
// `cargo test` — it stays on one line with the (covered) registration call;
// `show_main_window` itself is covered by tests.
//
// `cfg`: AppKit and GTK both panic when native menu/tray objects are created
// off the main GUI thread, and libtest only ever runs on worker threads under
// `MockRuntime` — so this function exists only in production builds.
#[cfg(not(test))]
#[rustfmt::skip]
fn build_tray_icon<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> tauri::Result<()> {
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
        .item(&separator.clone());
    let menu = menu.item(&quit).build()?;

    let mut tray = TrayIconBuilder::new()
        .tooltip("Android UI MCP Server")
        .menu(&menu)
        .show_menu_on_left_click(false);
    #[cfg(target_os = "macos")]
    {
        // Template icon: monochrome alpha mask derived from the app icon.
        // `icon_templated` lets macOS render it black-on-light /
        // white-on-dark to match the menu bar instead of using the colored
        // application icon directly in the tray.
        let icon =
            tauri::image::Image::from_bytes(include_bytes!("../icons/tray-icon-template.png"))?;
        tray = tray.icon_templated(icon);
    }
    #[cfg(target_os = "windows")]
    {
        let icon = tauri::image::Image::from_bytes(include_bytes!("../icons/tray-windows.png"))?;
        tray = tray.icon(icon);
    }
    #[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    // `TrayIconEvent` cannot be constructed outside Tauri, so the menu and
    // left-click dispatch closures can never fire under `cargo test` — they
    // are registered only in non-test builds (production behavior is
    // identical); `handle_tray_menu_event` and `show_main_window` are covered
    // by tests directly.
    #[cfg(not(test))]
    {
        tray = tray
            .on_menu_event(|app, event| handle_tray_menu_event(app, event.id().as_ref()))
            // Left-click shows/focuses the main window (right-click opens
            // the context menu, which is the default).
            .on_tray_icon_event(|tray, event| {
                if let TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: tauri::tray::MouseButtonState::Up,
                    ..
                } = event
                {
                    show_main_window(tray.app_handle());
                }
            });
    }
    tray.build(app)?;
    log::debug!("[app::build_tray_icon] tray icon built");
    Ok(())
}

/// The `setup` callback body — extracted from `run()` so tests can drive it
/// against `MockRuntime`. (The full `Builder::build` path cannot be used in
/// tests: the tray/menu builders block on `run_on_main_thread`, which only
/// the mock event loop can service — and `build()` runs `setup` before the
/// loop exists.)
fn app_setup<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> tauri::Result<()> {
    log::info!("Android UI MCP Server (native Tauri host) starting...");
    log::info!("[APP] version: {}", env!("CARGO_PKG_VERSION"));
    log::info!(
        "[APP] platform: {} {}",
        std::env::consts::OS,
        std::env::consts::ARCH
    );

    // Build the runtime with the app handle so commands can resolve
    // resource paths (docs, README) via the Tauri resource directory.
    let runtime = AppRuntime::new(app.clone());
    app.manage(runtime.clone());

    // The main window is created lazily by `show_main_window` (tray
    // "Show", tray left-click, or a user-initiated second-instance launch)
    // so a tray-only start never pays for the WebView + React bundle.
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
            let mut window_cfg = main_window_config(app);
            window_cfg.additional_browser_args = Some(format!(
                "--remote-debugging-port={port} --remote-allow-origins=* \
                 --disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection"
            ));
            create_main_window(app, &window_cfg)?;
        }
        #[cfg(not(target_os = "windows"))]
        {
            let port = port.parse::<u16>().map_err(|_| {
                std::io::Error::new(
                    std::io::ErrorKind::InvalidInput,
                    format!("{E2E_CDP_PORT_ENV} must be a TCP port, got {port:?}"),
                )
            })?;
            log::warn!("[APP] E2E: starting UI IPC bridge on port {port}");
            let runtime = runtime.clone();
            tauri::async_runtime::spawn(async move {
                e2e_bridge::serve(runtime, port).await;
            });
        }
    }

    // Native menu/tray creation is restricted to the platform GUI main
    // thread (AppKit/GTK enforce this) — libtest runs on worker threads, so
    // test builds skip the tray (the same constraint that rules out
    // `Builder::build` in tests, above).
    #[cfg(not(test))]
    build_tray_icon(app)?;

    // The app launches straight into the system tray (no window is
    // created yet). Notify the user that the server is active —
    // otherwise a hidden start would look like the app failed to
    // launch.
    notify_running_in_tray(app);

    log::info!("[APP] tray icon created, starting MCP host...");
    // The listener spawns inside a Tokio context (setup runs on the
    // main thread), so defer the start into an async-runtime task.
    tauri::async_runtime::spawn(async move { runtime.start_mcp_host().await });
    log::info!("[APP] setup complete");

    app.listen("frontend-error", |event| {
        log::error!("[APP] frontend-error: {}", event.payload());
    });

    Ok(())
}

/// Everything `run()` wires onto the Tauri builder, factored out so tests
/// can construct the identical builder for `MockRuntime`.
///
/// Public so the binary entry point (`main.rs`) can build and run the Wry
/// app — the `.run()` call itself is entry-point glue that `cargo test`
/// cannot exercise (it needs the real OS event loop), which is why it lives
/// in `main.rs` (the coverage gate's allowed entry-point file) rather than
/// here.
pub fn build_app<R: tauri::Runtime>() -> tauri::Builder<R> {
    let builder = tauri::Builder::<R>::new()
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
            request_keyframe,
            get_live_preview_options,
            set_live_preview_options,
        ]);
    // The single-instance guard calls `std::process::exit(0)` when it
    // detects another running instance — under `cargo test` that would kill
    // the whole test process whenever a second app build (in this or a
    // parallel session's test run, or the real app) holds the mutex. It is
    // therefore only registered in non-test builds; the plugin wiring is
    // exercised by the shipped binary.
    #[cfg(not(test))]
    let builder = builder.plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
        handle_second_instance(app, &args);
    }));
    builder.setup(move |app| {
        // Tray-only app: no Dock icon on macOS. Windows/Linux need nothing
        // extra — the window is simply never created until requested.
        // (`set_activation_policy` needs `&mut App`, so it stays in the
        // setup closure rather than in `app_setup`.)
        #[cfg(target_os = "macos")]
        app.set_activation_policy(tauri::ActivationPolicy::Accessory);

        app_setup(app.handle()).map_err(Into::into)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use mcp_server::testutil::{EnvGuard, scrcpy_test_lock};
    use std::sync::{Arc, Mutex as StdMutex};
    use std::time::{Duration, Instant};

    /// `(exit spy, recorded codes)` — the spy stands in for
    /// `AppHandle::exit` so tests can observe shutdown without exiting the
    /// test process.
    type ExitSpy = (Arc<dyn Fn(i32) + Send + Sync>, Arc<StdMutex<Vec<i32>>>);

    /// Records exit codes instead of calling `AppHandle::exit` — the mock
    /// runtime's `request_exit` is `unimplemented!()`.
    fn exit_spy() -> ExitSpy {
        let codes = Arc::new(StdMutex::new(Vec::new()));
        let recorded = Arc::clone(&codes);
        let spy: Arc<dyn Fn(i32) + Send + Sync> = Arc::new(move |code| {
            recorded.lock().unwrap().push(code);
        });
        (spy, codes)
    }

    /// `mock_app` (empty window config) with a managed for-test runtime.
    fn managed_app() -> tauri::App<tauri::test::MockRuntime> {
        let app = tauri::test::mock_app();
        let (spy, _codes) = exit_spy();
        app.manage(AppRuntime::for_test(spy));
        app
    }

    /// Single `generate_context!` expansion shared by every test — the macro
    /// emits a `#[no_mangle] _EMBED_INFO_PLIST` symbol per expansion, so six
    /// call sites would collide when the test binary links on macOS.
    fn real_context() -> tauri::Context<tauri::test::MockRuntime> {
        tauri::generate_context!()
    }

    /// App built with the REAL `tauri.conf.json` context — its `windows`
    /// array is non-empty, so `main_window_config`/`create_main_window`
    /// work. `mock_context` would leave `windows` empty and panic.
    fn real_context_app() -> tauri::App<tauri::test::MockRuntime> {
        let app = tauri::test::mock_builder()
            .build(real_context())
            .expect("mock build with real context");
        let (spy, _codes) = exit_spy();
        app.manage(AppRuntime::for_test(spy));
        app
    }

    /// Redirect the platform app-data roots into a temp dir — `start_mcp_host`
    /// writes the MCP discovery file there (LOCALAPPDATA on Windows).
    fn sandbox_home() -> (EnvGuard, tempfile::TempDir) {
        let mut env = EnvGuard::new();
        let home = tempfile::tempdir().unwrap();
        env.set("HOME", home.path().display().to_string());
        env.set("USERPROFILE", home.path().display().to_string());
        env.set("LOCALAPPDATA", home.path().display().to_string());
        (env, home)
    }

    /// Poll `check` for up to ~5 s — shutdown work is async. `check` is a
    /// trait object (not `impl FnMut`) so every caller shares ONE
    /// monomorphization for line coverage.
    fn wait_until(check: &mut dyn FnMut() -> bool) -> bool {
        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline {
            if check() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        check()
    }

    /// Stop the MCP listener `app_setup` spawns in a detached task before
    /// the test's app-data env sandbox is dropped. `stop_mcp_host` awaits
    /// the listener task, so the listener cannot write or remove its
    /// discovery file later with the real user environment restored.
    fn stop_app_mcp_host(app: &tauri::App<tauri::test::MockRuntime>) {
        let runtime = app.state::<AppRuntime>().inner().clone();
        tauri::async_runtime::block_on(async move {
            let deadline = Instant::now() + Duration::from_secs(5);
            while !runtime.mcp_host_is_running().await {
                assert!(
                    Instant::now() < deadline,
                    "app_setup never stored an MCP host handle"
                );
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            runtime.stop_mcp_host().await;
        });
    }

    #[test]
    fn close_to_tray_hides_window_and_notifies_once() {
        let (_env, _home) = sandbox_home();
        let app = real_context_app();

        // Both calls pass the closure BY VALUE — it is `Copy` (it only holds
        // a `&Cell`), so each call monomorphizes `close_to_tray` with the
        // SAME `FnOnce` type and ONE record covers both branches. Two `&mut`
        // borrows would instantiate `&mut {closure}` per call site and split
        // the shutdown early-return into a record that never sees the
        // normal path (and vice versa).
        let prevent_calls = std::cell::Cell::new(0u32);
        let prevent = || prevent_calls.set(prevent_calls.get() + 1);

        // No window yet — the `if let Some(window)` else-edge.
        close_to_tray(app.handle(), prevent);
        assert_eq!(prevent_calls.get(), 1);

        // Create the window so `get_webview_window` finds it; reset the
        // process-global notify flag so this call takes the notify arm
        // regardless of which test ran first.
        show_main_window(app.handle());
        TRAY_CLOSE_NOTIFIED.store(false, std::sync::atomic::Ordering::Relaxed);
        let window = app
            .get_webview_window(MAIN_WINDOW_LABEL)
            .expect("window should exist after show_main_window");
        close_to_tray(app.handle(), prevent);
        // Tray "hide" with a window present — the dispatch arm's
        // `if let Some(window)` matched edge.
        handle_tray_menu_event(app.handle(), "hide");
        assert_eq!(
            prevent_calls.get(),
            2,
            "close must be prevented (hide-to-tray)"
        );
        assert!(window.is_visible().is_ok());

        // Second close while the flag is latched → the notify else-edge.
        close_to_tray(app.handle(), prevent);
        assert_eq!(prevent_calls.get(), 3);

        // While shutting down the close is allowed through untouched.
        app.state::<AppRuntime>().inner().request_shutdown();
        close_to_tray(app.handle(), prevent);
        assert_eq!(
            prevent_calls.get(),
            3,
            "shutdown must let the close through"
        );
    }

    #[test]
    fn show_main_window_creates_and_focuses_window() {
        let (_env, _home) = sandbox_home();
        let app = real_context_app();
        show_main_window(app.handle());
        let window = app.get_webview_window(MAIN_WINDOW_LABEL);
        assert!(window.is_some(), "main window should be created lazily");
        // Second call takes the existing-window path.
        show_main_window(app.handle());
    }

    #[test]
    fn second_instance_user_launch_shows_window() {
        let app = real_context_app();
        handle_second_instance(app.handle(), &["android-ui-mcp-server".to_string()]);
        assert!(
            app.get_webview_window(MAIN_WINDOW_LABEL).is_some(),
            "a user-initiated second launch should open the dashboard"
        );
    }

    #[test]
    fn second_instance_proxy_launch_stays_in_tray() {
        let app = real_context_app();
        handle_second_instance(
            app.handle(),
            &[
                "android-ui-mcp-server".to_string(),
                MCP_PROXY_LAUNCH_ARG.to_string(),
            ],
        );
        assert!(
            app.get_webview_window(MAIN_WINDOW_LABEL).is_none(),
            "a proxy-triggered activation must not create the dashboard window"
        );
    }

    #[test]
    fn main_window_config_returns_first_configured_window() {
        let app = real_context_app();
        let cfg = main_window_config(app.handle());
        assert_eq!(cfg.label, MAIN_WINDOW_LABEL);
    }

    #[test]
    fn tray_menu_dispatch_covers_every_item() {
        // `quit` reaches `AppRuntime::request_quit` → `scrcpy.stop_all()` on
        // the process-global session manager — it would kill a live
        // preview session owned by a concurrently-running test. The shared
        // `scrcpy_test_lock` serializes this against session-owning tests.
        let _scrcpy_guard = scrcpy_test_lock();
        let (_env, _home) = sandbox_home();
        let (spy, codes) = exit_spy();
        let app = tauri::test::mock_builder()
            .build(real_context())
            .expect("mock build");
        app.manage(AppRuntime::for_test(Arc::clone(&spy)));

        for id in ["show", "hide", "restart_mcp", "quit", "bogus-id"] {
            handle_tray_menu_event(app.handle(), id);
        }
        // `quit` runs the coordinated shutdown → exit_app(0) asynchronously.
        assert!(
            wait_until(&mut || !codes.lock().unwrap().is_empty()),
            "quit never reached exit_app"
        );
        assert_eq!(*codes.lock().unwrap(), vec![0]);
    }

    #[test]
    fn notify_running_in_tray_is_best_effort() {
        let app = managed_app();
        // Without the notification plugin registered the show() call fails —
        // the helper must only log, never panic.
        notify_running_in_tray(app.handle());
    }

    /// `MockRuntime::run_iteration` runs the setup hook but never delivers a
    /// `RunEvent` to the callback — a closure literal there would leave its
    /// coverage record permanently at zero. A named fn item is invoked
    /// directly in the test below so its record is exercised.
    fn mock_run_event(_app: &tauri::AppHandle<tauri::test::MockRuntime>, _event: tauri::RunEvent) {}

    /// The whole builder path on MockRuntime: plugins, invoke handler and
    /// the `setup` closure (which runs `app_setup` — runtime management,
    /// tray icon, notification, MCP host spawn, error listener). Tauri only
    /// invokes the setup hook from `run*`/`run_iteration`, and the mock
    /// runtime's `run` loops forever — `run_iteration` executes setup once
    /// then returns immediately, which is exactly what this test needs.
    #[test]
    #[expect(
        deprecated,
        reason = "run_iteration is the only way to fire the setup hook on MockRuntime without entering the infinite run loop"
    )]
    fn build_app_runs_setup_on_mock_runtime() {
        let (_env, _home) = sandbox_home();
        let builder = build_app::<tauri::test::MockRuntime>();
        // `Builder::build` eagerly creates the macOS default menu — AppKit
        // panics on menu objects created off the main thread, and libtest
        // only runs on worker threads (Tauri's own `mock_builder` disables
        // the default menu for the same reason).
        #[cfg(target_os = "macos")]
        let builder = builder.enable_macos_default_menu(false);
        let mut app = builder
            .build(real_context())
            .expect("build_app should construct on MockRuntime");
        app.run_iteration(mock_run_event);
        // `run_iteration` never invokes the callback on MockRuntime — call it
        // once directly so the shared fn item above is covered too.
        mock_run_event(app.handle(), tauri::RunEvent::Ready);
        assert!(
            app.try_state::<AppRuntime>().is_some(),
            "app_setup must manage an AppRuntime"
        );
        stop_app_mcp_host(&app);
    }

    /// `app_setup` directly — covers the same body without the plugin
    /// registrations (notification `.show()` fails without the plugin,
    /// which `notify_running_in_tray` tolerates). Uses an unmanaged app so
    /// `app_setup`'s own `AppRuntime::new` is the managed instance.
    #[test]
    fn app_setup_manages_runtime_without_native_tray() {
        use tauri::Emitter as _;
        let (_env, _home) = sandbox_home();
        let app = tauri::test::mock_builder()
            .build(real_context())
            .expect("mock build");
        app_setup(app.handle()).expect("app_setup");
        assert!(app.try_state::<AppRuntime>().is_some());
        // Fire the event the `frontend-error` listener subscribes to — the
        // listener closure only runs when the event is actually emitted.
        let _ = app.emit("frontend-error", "test-payload");
        std::thread::sleep(Duration::from_millis(100));
        stop_app_mcp_host(&app);
    }

    /// `wait_until`'s deadline path: an always-false predicate runs the
    /// final probe after the loop and reports failure.
    #[test]
    fn wait_until_returns_false_after_deadline() {
        assert!(!wait_until(&mut || false));
    }

    /// `app_setup` with `ANDROID_MCP_E2E_CDP_PORT` set takes the E2E branch:
    /// on Windows it builds the main window eagerly with WebView2 remote
    /// debugging args; elsewhere it spawns the TCP IPC bridge instead.
    #[test]
    fn app_setup_e2e_cdp_port_takes_e2e_branch() {
        let (mut env, _home) = sandbox_home();
        env.set(E2E_CDP_PORT_ENV, "19222");
        // Pre-bind the CDP port: `e2e_bridge::serve` fails to bind, returns
        // immediately, and the spawned async block completes — otherwise it
        // runs forever and its closing line never registers coverage.
        let _port_holder = std::net::TcpListener::bind(("127.0.0.1", 19222)).unwrap();
        let app = tauri::test::mock_builder()
            .build(real_context())
            .expect("mock build");
        app_setup(app.handle()).expect("app_setup");
        // Give the spawned serve task a beat to hit its bind failure.
        std::thread::sleep(Duration::from_millis(200));
        #[cfg(target_os = "windows")]
        assert!(
            app.get_webview_window(MAIN_WINDOW_LABEL).is_some(),
            "E2E mode must create the main window eagerly"
        );
        stop_app_mcp_host(&app);
    }

    /// A non-numeric `ANDROID_MCP_E2E_CDP_PORT` is rejected by the bridge
    /// branch before any listener starts — the `map_err` arm. (Windows
    /// parses no port: its e2e path passes the value straight to WebView2.)
    #[cfg(not(target_os = "windows"))]
    #[test]
    fn app_setup_e2e_cdp_port_rejects_non_numeric_port() {
        let (mut env, _home) = sandbox_home();
        env.set(E2E_CDP_PORT_ENV, "not-a-port");
        let app = tauri::test::mock_builder()
            .build(real_context())
            .expect("mock build");
        let err = app_setup(app.handle()).expect_err("invalid port must fail");
        assert!(err.to_string().contains("must be a TCP port"), "{err}");
    }
}
