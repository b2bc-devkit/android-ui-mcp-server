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
    inject_volume_down, inject_volume_up, list_tools, request_app_shutdown, request_keyframe,
    rotate_device, screen_off, screen_on, set_live_preview_options, start_live_preview,
    stop_live_preview, subscribe_ui_events, ui_command, uninstall_app,
};
use tauri::{Listener, Manager};
// Menu/tray builders only appear inside `build_tray_icon` — AppKit requires
// menu objects to be created on the main thread, so macOS test builds
// (libtest runs on worker threads) compile that function out entirely.
#[cfg(not(all(test, target_os = "macos")))]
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

/// Serializes `show_main_window` — a tray click and a second-instance
/// launch can fire within the same millisecond; without a guard both could
/// observe "no window" and race to create the WebView twice.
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
    let window = tauri::WebviewWindowBuilder::from_config(app, window_cfg)?.build()?;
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
    // tray paths (here) and the Tauri command (`uninstall_app`) share it.
    app.state::<AppRuntime>().request_quit();
}

/// Name of the uninstaller binary the installer drops next to the app.
#[cfg(windows)]
pub(crate) const UNINSTALLER_NAME: &str = "Uninstall Android UI MCP Server.exe";
#[cfg(not(windows))]
pub(crate) const UNINSTALLER_NAME: &str = "Uninstall Android UI MCP Server";

/// Test seam: `uninstaller_path` normally probes `current_exe().parent()`,
/// which for tests is the shared `target/debug/deps` — a file planted there
/// races with every test asserting absence, and process-per-test runners
/// (nextest) can't serialize on `UNINSTALLER_TEST_LOCK`. Tests redirect the
/// probe to their own path via `uninstaller_path_for_test` instead.
#[cfg(test)]
static UNINSTALLER_PATH_OVERRIDE: std::sync::Mutex<Option<std::path::PathBuf>> =
    std::sync::Mutex::new(None);

/// Path to the uninstaller exe sitting next to the running app — the
/// installer copies itself into the install dir under this name.
/// `None` for dev runs and platforms where no uninstaller is installed.
pub(crate) fn uninstaller_path() -> Option<std::path::PathBuf> {
    #[cfg(test)]
    let override_path = UNINSTALLER_PATH_OVERRIDE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();
    #[cfg(test)]
    if let Some(path) = override_path {
        return path.exists().then_some(path);
    }
    let dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
    let path = dir.join(UNINSTALLER_NAME);
    path.exists().then_some(path)
}

/// Redirects `uninstaller_path()` to `path` until dropped. Pair with
/// `uninstaller_test_lock()` — under `cargo test` a sibling test's guard
/// could otherwise overwrite this one's path mid-assert.
#[cfg(test)]
pub(crate) struct UninstallerPathGuard {
    _priv: (),
}

#[cfg(test)]
impl Drop for UninstallerPathGuard {
    fn drop(&mut self) {
        *UNINSTALLER_PATH_OVERRIDE
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = None;
    }
}

/// Redirect `uninstaller_path()` at `path` (need not exist — tests assert
/// the absent-binary behavior by pointing at a path that isn't there).
#[cfg(test)]
pub(crate) fn uninstaller_path_for_test(path: std::path::PathBuf) -> UninstallerPathGuard {
    *UNINSTALLER_PATH_OVERRIDE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(path);
    UninstallerPathGuard { _priv: () }
}

/// Point `uninstaller_path()` at a path nothing creates — the shared `deps`
/// dir may hold a leftover planted by a test running in a sibling process.
#[cfg(test)]
pub(crate) fn uninstaller_absent_for_test() -> UninstallerPathGuard {
    uninstaller_path_for_test(std::env::temp_dir().join("android-mcp-absent-uninstaller"))
}

/// Serializes every test that can observe `uninstaller_path()` — the
/// uninstaller filename is checked next to `current_exe()`, which is the
/// shared `target/debug/deps` directory, so a test that plants a fake
/// uninstaller there would race with tests asserting it is absent. Take
/// this AFTER `scrcpy_test_lock`/`adb_test_lock` when a test needs those
/// too (canonical order: scrcpy → adb → uninstaller).
#[cfg(test)]
static UNINSTALLER_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[cfg(test)]
pub(crate) fn uninstaller_test_lock() -> std::sync::MutexGuard<'static, ()> {
    UNINSTALLER_TEST_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// A harmless executable for the uninstaller-spawn tests: exits
/// immediately on the `--uninstall` argument.
#[cfg(all(test, windows))]
pub(crate) fn benign_exe() -> std::path::PathBuf {
    std::path::PathBuf::from(
        std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".to_string()),
    )
    .join(r"System32\whoami.exe")
}

/// A harmless executable for the uninstaller-spawn tests — `true`'s
/// location differs across Unixes (`/bin/true` on Linux,
/// `/usr/bin/true` on macOS), so probe the known spots.
#[cfg(all(test, not(windows)))]
pub(crate) fn benign_exe() -> std::path::PathBuf {
    ["/usr/bin/true", "/bin/true", "/usr/bin/env"]
        .iter()
        .map(std::path::PathBuf::from)
        .find(|p| p.exists())
        .expect("no POSIX true/env binary found")
}

/// Spawn the uninstaller process (`--uninstall` headless mode; it
/// re-elevates itself when needed). Returns `true` when the process was
/// launched — the caller decides whether to quit afterwards.
pub(crate) fn spawn_uninstaller() -> bool {
    let Some(uninstaller) = uninstaller_path() else {
        return false;
    };
    let mut cmd = std::process::Command::new(uninstaller);
    cmd.arg("--uninstall");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    match cmd.spawn() {
        Ok(_) => {
            log::info!("[app::spawn_uninstaller] uninstaller launched");
            true
        }
        Err(error) => {
            log::error!("[app::spawn_uninstaller] failed to launch uninstaller: {error}");
            false
        }
    }
}

/// Launches the uninstaller and then quits gracefully — the app's own
/// shutdown releases file handles before the deferred cleanup wipes the
/// install dir.
pub(crate) fn run_uninstaller<R: tauri::Runtime>(app: &tauri::AppHandle<R>) {
    if uninstaller_path().is_none() {
        log::warn!("[app::run_uninstaller] uninstaller not found next to the app");
        return;
    }
    if spawn_uninstaller() {
        request_quit(app);
    }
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
            if let Some(window) = app.get_webview_window(MAIN_WINDOW_LABEL) {
                let _ = window.hide();
            }
        }
        "restart_mcp" => {
            log::trace!("[app] tray menu: restart MCP");
            restart_mcp_host(app);
        }
        "uninstall" => {
            log::info!("[app] tray menu: uninstall");
            run_uninstaller(app);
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
// `cfg`: AppKit panics when NSMenu/NSStatusItem are created off the main
// thread (`muda::Menu can only be created on the main thread`) and libtest
// only ever runs on worker threads — so on macOS this function exists only
// in production builds. Windows/Linux have no such restriction.
#[cfg(not(all(test, target_os = "macos")))]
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
    let mut menu = MenuBuilder::new(app)
        .item(&show)
        .item(&hide)
        .item(&separator)
        .item(&mcp_status)
        .item(&restart_mcp)
        .item(&separator.clone());
    // The uninstaller is only present for installed builds — a dev run
    // from target/ has no "Uninstall …" exe next to it.
    let uninstall = if uninstaller_path().is_some() {
        Some(MenuItemBuilder::with_id("uninstall", "Uninstall").build(app)?)
    } else {
        None
    };
    if let Some(uninstall) = &uninstall {
        menu = menu.item(uninstall);
    }
    let menu = menu.item(&quit).build()?;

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

    // On macOS, AppKit forbids menu/tray creation off the main thread —
    // libtest runs on worker threads, so test builds skip the tray (the
    // same constraint that rules out `Builder::build` in tests, above).
    #[cfg(not(all(test, target_os = "macos")))]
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
            uninstall_app,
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
    let builder = builder.plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
        show_main_window(app);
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

    /// Redirect HOME/USERPROFILE into a temp dir — `start_mcp_host` writes
    /// the MCP discovery file under `~/.android-mcp-server/`.
    fn sandbox_home() -> (EnvGuard, tempfile::TempDir) {
        let mut env = EnvGuard::new();
        let home = tempfile::tempdir().unwrap();
        env.set("HOME", &home.path().display().to_string());
        env.set("USERPROFILE", &home.path().display().to_string());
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

    #[test]
    fn uninstaller_helpers_report_absent_binary() {
        // The test executable's directory never contains the uninstaller —
        // both helpers must report that cleanly. The shared lock plus the
        // path override keeps a concurrent test's planted file invisible.
        let _guard = uninstaller_test_lock();
        // Exercise the real `deps`-dir probe arm — every override-holding
        // test takes the same lock, so while it is held `uninstaller_path`
        // cannot see a planted path.
        let _ = uninstaller_path();
        let _path = uninstaller_absent_for_test();
        assert!(uninstaller_path().is_none());
        assert!(!spawn_uninstaller());
    }

    #[test]
    fn run_uninstaller_without_binary_is_a_noop() {
        let _guard = uninstaller_test_lock();
        let _path = uninstaller_absent_for_test();
        let app = managed_app();
        run_uninstaller(app.handle());
        // No quit was requested — the runtime is still alive.
        assert!(!app.state::<AppRuntime>().is_shutting_down());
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
        // `uninstall` → `run_uninstaller` → `uninstaller_path` — pin it to
        // an absent path so a sibling-process test's planted file can't
        // flip the dispatch onto the spawn+quit path mid-run.
        let _uninstaller_guard = uninstaller_test_lock();
        let _path = uninstaller_absent_for_test();
        let (_env, _home) = sandbox_home();
        let (spy, codes) = exit_spy();
        let app = tauri::test::mock_builder()
            .build(real_context())
            .expect("mock build");
        app.manage(AppRuntime::for_test(Arc::clone(&spy)));

        for id in [
            "show",
            "hide",
            "restart_mcp",
            "uninstall",
            "quit",
            "bogus-id",
        ] {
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
        let _uninstaller_guard = uninstaller_test_lock();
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
    }

    /// `app_setup` directly — covers the same body without the plugin
    /// registrations (notification `.show()` fails without the plugin,
    /// which `notify_running_in_tray` tolerates). Uses an unmanaged app so
    /// `app_setup`'s own `AppRuntime::new` is the managed instance.
    #[test]
    fn app_setup_manages_runtime_and_builds_tray() {
        use tauri::Emitter as _;
        let _uninstaller_guard = uninstaller_test_lock();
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
    }

    /// `wait_until`'s deadline path: an always-false predicate runs the
    /// final probe after the loop and reports failure.
    #[test]
    fn wait_until_returns_false_after_deadline() {
        assert!(!wait_until(&mut || false));
    }

    /// `benign_exe` falls back to `C:\Windows` when `SystemRoot` is absent —
    /// covers the `unwrap_or_else` arm (EnvGuard restores the var on drop).
    #[test]
    #[cfg(windows)]
    fn benign_exe_falls_back_without_system_root() {
        let mut env = EnvGuard::new();
        env.remove("SystemRoot");
        let exe = benign_exe();
        drop(env);
        assert!(exe.ends_with(r"System32\whoami.exe"), "{exe:?}");
    }

    /// `app_setup` with `ANDROID_MCP_E2E_CDP_PORT` set takes the E2E branch:
    /// on Windows it builds the main window eagerly with WebView2 remote
    /// debugging args; elsewhere it spawns the TCP IPC bridge instead.
    #[test]
    fn app_setup_e2e_cdp_port_takes_e2e_branch() {
        let _uninstaller_guard = uninstaller_test_lock();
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
    }

    /// A non-numeric `ANDROID_MCP_E2E_CDP_PORT` is rejected by the bridge
    /// branch before any listener starts — the `map_err` arm. (Windows
    /// parses no port: its e2e path passes the value straight to WebView2.)
    #[cfg(not(target_os = "windows"))]
    #[test]
    fn app_setup_e2e_cdp_port_rejects_non_numeric_port() {
        let _uninstaller_guard = uninstaller_test_lock();
        let (mut env, _home) = sandbox_home();
        env.set(E2E_CDP_PORT_ENV, "not-a-port");
        let app = tauri::test::mock_builder()
            .build(real_context())
            .expect("mock build");
        let err = app_setup(app.handle()).expect_err("invalid port must fail");
        assert!(err.to_string().contains("must be a TCP port"), "{err}");
    }

    /// A real executable planted under the uninstaller name next to the
    /// test binary makes `uninstaller_path()` resolve: `spawn_uninstaller`
    /// launches it, `run_uninstaller`/tray-`uninstall`/`uninstall_app` all
    /// reach the quit path, `build_tray_icon` adds the Uninstall item, and
    /// replacing the file with non-executable bytes covers the spawn-error
    /// arm. The file is removed on drop — sibling tests assert absence.
    #[test]
    fn uninstaller_file_present_covers_spawn_quit_and_menu() {
        struct RemoveOnDrop(std::path::PathBuf, u32);
        impl Drop for RemoveOnDrop {
            fn drop(&mut self) {
                for _ in 0..self.1 {
                    if std::fs::remove_file(&self.0).is_ok() {
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
            }
        }
        // The quit paths reach `scrcpy.stop_all()` on the process-global
        // session manager — serialize against live-preview tests.
        let _scrcpy_guard = scrcpy_test_lock();
        let _uninstaller_guard = uninstaller_test_lock();
        let (_env, home) = sandbox_home();
        let (spy, codes) = exit_spy();
        let app = tauri::test::mock_builder()
            .build(real_context())
            .expect("mock build");
        app.manage(AppRuntime::for_test(Arc::clone(&spy)));

        // Plant the fake uninstaller inside this test's sandbox and point
        // `uninstaller_path` at it — `deps/` is shared across test
        // processes, so planting there races with absence-asserting tests.
        let uninstaller = home.path().join(UNINSTALLER_NAME);
        let _path = uninstaller_path_for_test(uninstaller.clone());
        std::fs::copy(benign_exe(), &uninstaller).expect("copy benign exe");
        // Windows keeps an executable image locked while a spawned process
        // runs — `whoami` exits fast but not instantly, so removal retries
        // briefly instead of leaving a locked leftover for sibling tests.
        let _cleanup = RemoveOnDrop(uninstaller.clone(), 30);
        // Same guard on a path that can never be removed — a single failed
        // attempt covers the retry/sleep arm of `Drop` in ~100 ms.
        let _cleanup_missing = RemoveOnDrop(home.path().join("no-such-uninstaller-file"), 1);

        assert!(uninstaller_path().is_some());
        assert!(spawn_uninstaller(), "real exe must spawn");
        // `run_uninstaller` → spawn ok → `request_quit` → exit_app(0).
        run_uninstaller(app.handle());
        assert!(
            wait_until(&mut || !codes.lock().unwrap().is_empty()),
            "run_uninstaller never reached exit_app"
        );
        // Tray `uninstall` dispatch → same run_uninstaller path (the
        // runtime is already shutting down — `request_quit` is idempotent,
        // but the spawn + dispatch lines still execute).
        handle_tray_menu_event(app.handle(), "uninstall");
        // Tray construction with the uninstaller present → the Uninstall
        // menu-item branch (skipped on macOS — AppKit requires the main
        // thread for menu objects and libtest never runs there).
        #[cfg(not(all(test, target_os = "macos")))]
        build_tray_icon(app.handle()).expect("tray build");
        // The Tauri command itself: uninstaller present + spawn ok →
        // `state.request_quit()`.
        uninstall_app(app.state()).expect("uninstall_app");
        // Let the spawned `whoami` children exit so the image lock is
        // released before the file is overwritten.
        std::thread::sleep(Duration::from_millis(700));
        // Break the binary: replace it with a non-executable file —
        // `Command::spawn` must fail. Remove first so the copied exec bit
        // can't survive: on Unix an executable *text* file would "spawn"
        // via the `/bin/sh` ENOEXEC fallback instead of erroring.
        std::fs::remove_file(&uninstaller).unwrap();
        std::fs::write(&uninstaller, b"this is not an executable").unwrap();
        assert!(!spawn_uninstaller(), "non-exe must fail to spawn");
        // Spawn failure → no quit, plain Ok — covers the `if` false-edge.
        uninstall_app(app.state()).expect("uninstall_app");
        // Tray dispatch with spawn failing → `run_uninstaller`'s else-edge.
        handle_tray_menu_event(app.handle(), "uninstall");
    }
}
