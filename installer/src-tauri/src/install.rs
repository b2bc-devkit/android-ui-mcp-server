use crate::detect;
#[cfg(feature = "online")]
use crate::download;
use crate::extract;
use crate::privilege;
use crate::registry;
use crate::scope::InstallScope;
use crate::setup_runner;
use crate::shortcuts;
use serde::{Deserialize, Serialize};
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::{Emitter, Runtime, Window};

#[derive(Default)]
pub(crate) struct InstallState {
    pub(crate) installing: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct InstallRequest {
    pub(crate) path: String,
    pub(crate) mcp_client_ids: Vec<String>,
    pub(crate) launch_after: bool,
    pub(crate) scope: InstallScope,
}

#[derive(Clone, Serialize)]
struct ProgressPayload {
    phase: String,
    percent: u64,
    message: String,
    error: bool,
}

pub(crate) fn run_install<R: Runtime>(
    window: &Window<R>,
    state: &Mutex<InstallState>,
    request: &InstallRequest,
) -> Result<(), String> {
    {
        let mut state = state
            .lock()
            .map_err(|_| "Installer state lock is unavailable.".to_string())?;
        if state.installing {
            return Err("An installation is already running.".to_string());
        }
        state.installing = true;
    }

    let result = run_install_inner(window, request);
    // Reset the flag even if the mutex was poisoned mid-install — leaving
    // `installing` stuck would block every future install.
    let mut state = state
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    state.installing = false;
    drop(state);
    if let Err(error) = &result {
        emit_error_progress(window, "failed", error);
    }
    result
}

pub(crate) fn requires_elevation(request: &InstallRequest) -> bool {
    request.scope == InstallScope::AllUsers || detect::has_per_machine_installation()
}

fn run_install_inner<R: Runtime>(
    window: &Window<R>,
    request: &InstallRequest,
) -> Result<(), String> {
    if requires_elevation(request) && !privilege::is_elevated() {
        return Err(
            "Administrator permission is required for the selected installation or to remove an existing all-users installation."
                .to_string(),
        );
    }

    let install_dir = PathBuf::from(&request.path);
    if install_dir.as_os_str().is_empty() {
        return Err("Select a valid installation directory.".to_string());
    }
    // Validate install path — must be absolute and not contain path traversal.
    if !install_dir.is_absolute() {
        return Err("Installation path must be an absolute path.".to_string());
    }
    if install_dir
        .components()
        .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return Err("Installation path must not contain '..' components.".to_string());
    }

    emit_progress(window, "preparing", 0, "Preparing installation...");
    for message in detect::remove_existing_installations()? {
        emit_progress(window, "preparing", 0, &message);
    }
    verify_install_dir_writable(&install_dir)?;

    emit_progress(window, "preparing", 5, "Locating application package...");
    // When both features are enabled the online path wins — the offline
    // bundle lookup is skipped entirely (it would be shadowed anyway).
    #[cfg(all(feature = "offline", not(feature = "online")))]
    let zip_path = extract::get_bundled_zip_path()
        .ok_or_else(|| "Bundled app-package.zip was not found.".to_string())?;

    #[cfg(feature = "online")]
    let zip_path = {
        emit_progress(
            window,
            "downloading",
            5,
            "Downloading application package...",
        );
        let temp_zip = std::env::temp_dir().join(format!(
            "android-mcp-app-package-{}.zip",
            std::process::id()
        ));
        download::download_app_package(&temp_zip, window)?;
        temp_zip
    };

    if !zip_path.exists() {
        return Err(format!("App package not found: {}", zip_path.display()));
    }

    emit_progress(window, "extracting", 10, "Extracting application files...");
    let extract_result = extract::extract_zip(&zip_path, &install_dir, window);

    // Always clean up the temp zip file, even if extraction failed.
    let _ = std::fs::remove_file(&zip_path);

    extract_result?;

    emit_progress(window, "finalizing", 100, "Creating shortcuts...");
    shortcuts::create_shortcuts(&install_dir, request.scope)?;

    // Install the uninstaller and write the registry entry BEFORE configuring
    // MCP clients. If the registry write fails, we return early without
    // writing MCP configs, so users don't end up with clients pointing to a
    // non-uninstallable application.
    install_uninstaller_and_registry(window, &install_dir, request.scope)?;

    emit_progress(window, "configuring", 100, "Configuring MCP clients...");
    if !request.mcp_client_ids.is_empty() {
        setup_runner::run_setup(&install_dir, &request.mcp_client_ids)?;
    }
    emit_progress(window, "configuring", 100, "MCP clients configured.");

    // Note: The application is NOT launched here. The frontend launches it
    // via the `launch_app` Tauri command when the user clicks "Finish" and
    // only if the "Launch now" checkbox is checked. This gives the user
    // control over whether the app starts.

    emit_progress(window, "done", 100, "Installation completed successfully!");
    Ok(())
}

/// Copy the uninstaller binary into the install dir and write the registry entry.
fn install_uninstaller_and_registry<R: Runtime>(
    window: &Window<R>,
    install_dir: &Path,
    scope: InstallScope,
) -> Result<(), String> {
    emit_progress(window, "finalizing", 100, "Installing Rust uninstaller...");
    #[cfg(windows)]
    {
        let uninstaller_dest = install_dir.join("Uninstall Android UI MCP Server.exe");
        std::fs::copy(current_exe().map_err(|e| e.to_string())?, &uninstaller_dest)
            .map_err(|e| format!("Failed to install the Rust uninstaller: {e}"))?;
    }

    emit_progress(window, "finalizing", 100, "Writing registry entries...");
    registry::write_uninstall_entry(
        install_dir,
        env!("CARGO_PKG_VERSION"),
        "Marcin Uliasz",
        scope,
    )?;
    Ok(())
}

fn verify_install_dir_writable(install_dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(install_dir).map_err(|e| {
        format!(
            "Failed to create install directory {}: {e}",
            install_dir.display()
        )
    })?;
    let probe = install_dir.join(".android-ui-mcp-write-test");
    std::fs::write(&probe, b"write-test").map_err(|e| {
        format!(
            "The installer cannot write to {}: {e}",
            install_dir.display()
        )
    })?;
    remove_write_probe(&probe)
        .map_err(|e| format!("Failed to remove installation write probe: {e}"))
}

/// `std::env::current_exe` wrapper with test-only failure injection —
/// shared seam shape with the other modules that resolve the exe path.
/// Only the Windows uninstaller-copy path calls it.
#[cfg(windows)]
fn current_exe() -> std::io::Result<PathBuf> {
    #[cfg(test)]
    {
        if let Some(path) = crate::test_support::current_exe_path_override() {
            return Ok(path);
        }
        if crate::test_support::take_current_exe_failure() {
            return Err(std::io::Error::other("test-injected current_exe failure"));
        }
    }
    std::env::current_exe()
}

/// Removes the write probe — isolated so tests can inject a removal
/// failure after a successful probe write.
fn remove_write_probe(probe: &Path) -> std::io::Result<()> {
    #[cfg(test)]
    if crate::test_support::take_probe_remove_fail() {
        return Err(std::io::Error::other("test-injected probe removal failure"));
    }
    std::fs::remove_file(probe)
}

pub(crate) fn launch_application(install_dir: &Path) {
    // On macOS launch through LaunchServices (`open`) instead of spawning
    // the binary directly: a spawned child inherits the installer's TCC
    // "responsible process" identity (e.g. Local Network permission would
    // be attributed to com.androidmcp.uiserver.installer on the DMG, not
    // to the app itself). `open` makes the app its own responsible process.
    #[cfg(target_os = "macos")]
    {
        let app_path = install_dir.join("Android UI MCP Server.app");
        match std::process::Command::new("open").arg(&app_path).spawn() {
            Ok(_) => log::info!("Launched application via open: {}", app_path.display()),
            Err(e) => log::error!("Failed to launch application {}: {}", app_path.display(), e),
        }
    }

    // After the Tauri migration, the installed app is a single Tauri binary
    // (no Electron launcher.cjs).
    #[cfg(not(target_os = "macos"))]
    {
        #[cfg(windows)]
        let exe_name = "Android UI MCP Server.exe";
        #[cfg(all(unix, not(target_os = "macos")))]
        let exe_name = "android-ui-mcp-server";

        let exe_path = install_dir.join(exe_name);
        let mut cmd = std::process::Command::new(&exe_path);
        // NOTE: do not set `current_dir` to the install dir — the launched
        // app would hold a working-directory handle on it, so a later
        // reinstall could not delete the directory while the app runs.
        #[cfg(windows)]
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW — prevent console flash
        match cmd.spawn() {
            Ok(_) => log::info!("Launched application: {}", exe_path.display()),
            Err(e) => log::error!("Failed to launch application {}: {}", exe_path.display(), e),
        }
    }
}

fn emit_progress<R: Runtime>(window: &Window<R>, phase: &str, percent: u64, message: &str) {
    emit_payload(
        window,
        ProgressPayload {
            phase: phase.to_string(),
            percent,
            message: message.to_string(),
            error: false,
        },
    );
}

/// Emit a progress event flagged as an error so the frontend shows the failure state.
fn emit_error_progress<R: Runtime>(window: &Window<R>, phase: &str, message: &str) {
    emit_payload(
        window,
        ProgressPayload {
            phase: phase.to_string(),
            percent: 0,
            message: message.to_string(),
            error: true,
        },
    );
}

fn emit_payload<R: Runtime>(window: &Window<R>, payload: ProgressPayload) {
    let _ = window.emit("install-progress", payload);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scope::InstallScope;
    use crate::test_support::{temp_dir, test_lock};
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    fn mock_window() -> (
        tauri::App<tauri::test::MockRuntime>,
        tauri::Window<tauri::test::MockRuntime>,
    ) {
        let app = crate::test_support::mock_app();
        let window = crate::test_support::mock_window(&app);
        (app, window)
    }

    fn request(path: &Path, scope: InstallScope) -> InstallRequest {
        InstallRequest {
            path: path.display().to_string(),
            mcp_client_ids: vec![],
            launch_after: false,
            scope,
        }
    }

    /// Creates a minimal valid app-package zip and points the bundled-zip
    /// override at it.
    fn arm_bundled_zip(dir: &Path) -> PathBuf {
        let zip_path = dir.join("app-package.zip");
        let file = std::fs::File::create(&zip_path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        let options =
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        zip.start_file("Android UI MCP Server.exe", options)
            .unwrap();
        zip.write_all(b"fake-app").unwrap();
        zip.start_file("android-mcp-proxy.exe", options).unwrap();
        zip.write_all(b"fake-proxy").unwrap();
        zip.finish().unwrap();
        crate::test_support::set_bundled_zip(Some(zip_path.clone()));
        zip_path
    }

    /// Serves `zip_path`'s bytes over a local HTTP server and points the
    /// online download-URL override at it (no-op under `offline`).
    fn arm_download_source(zip_path: &Path) {
        #[cfg(feature = "online")]
        {
            let body = std::fs::read(zip_path).unwrap();
            let len = u64::try_from(body.len()).unwrap();
            let port = crate::test_support::spawn_http_server("200 OK", &[], body, Some(len));
            crate::test_support::set_download_url(Some(format!(
                "http://127.0.0.1:{port}/app-package.zip"
            )));
            // No expected hash → verify_hash takes the warn-and-continue arm.
            crate::test_support::set_expected_sha256(None);
        }
        #[cfg(not(feature = "online"))]
        let _ = zip_path;
    }

    /// Arms all overrides needed for a successful install into `install_dir`:
    /// elevated, empty existing installs, temp shortcut dirs, app package
    /// (bundled zip offline / local HTTP download online).
    fn arm_successful_install(root: &Path, _install_dir: &Path) -> PathBuf {
        crate::test_support::set_elevated_override(Some(true));
        crate::test_support::set_existing_installations(Some(vec![]));
        let desktop = root.join("desktop");
        let start_menu = root.join("start-menu");
        crate::test_support::set_shortcut_dirs(Some((desktop, start_menu)));
        let zip_path = arm_bundled_zip(root);
        arm_download_source(&zip_path);
        zip_path
    }

    fn disarm_install() {
        crate::test_support::set_elevated_override(None);
        crate::test_support::set_existing_installations(None);
        crate::test_support::set_shortcut_dirs(None);
        crate::test_support::set_bundled_zip(None);
        crate::test_support::disarm_bundled_zip_missing();
        crate::test_support::disarm_registry_write_fail();
        #[cfg(feature = "online")]
        {
            crate::test_support::set_download_url(None);
            crate::test_support::set_expected_sha256(None);
            crate::test_support::disarm_download_noop();
        }
    }

    #[test]
    fn requires_elevation_matrix() {
        let _guard = test_lock();
        crate::test_support::set_existing_installations(Some(vec![]));

        // AllUsers scope always requires elevation.
        assert!(requires_elevation(&request(
            Path::new("C:\\x"),
            InstallScope::AllUsers
        )));
        // CurrentUser + no per-machine installs → no elevation.
        assert!(!requires_elevation(&request(
            Path::new("C:\\x"),
            InstallScope::CurrentUser
        )));
        // CurrentUser + existing all-users install → elevation required.
        crate::test_support::set_existing_installations(Some(vec![
            crate::detect::ExistingInstall {
                install_dir: PathBuf::from("C:\\Program Files\\Android UI MCP Server"),
                scope: InstallScope::AllUsers,
            },
        ]));
        assert!(requires_elevation(&request(
            Path::new("C:\\x"),
            InstallScope::CurrentUser
        )));
        crate::test_support::set_existing_installations(None);
    }

    #[test]
    fn run_install_rejects_when_already_installing() {
        let _guard = test_lock();
        let (_app, window) = mock_window();
        let state = Mutex::new(InstallState { installing: true });
        let req = request(Path::new("C:\\temp"), InstallScope::CurrentUser);
        let err = run_install(&window, &state, &req).expect_err("should fail");
        assert!(err.contains("already running"), "got: {err}");
    }

    #[cfg(windows)]
    #[test]
    fn run_install_requires_elevation_for_all_users() {
        let _guard = test_lock();
        let (_app, window) = mock_window();
        let state = Mutex::new(InstallState::default());
        crate::test_support::set_elevated_override(Some(false));
        crate::test_support::set_existing_installations(Some(vec![]));

        let root = temp_dir("install-noelev");
        let req = request(&root.path().join("dest"), InstallScope::AllUsers);
        let err = run_install(&window, &state, &req).expect_err("should fail");
        assert!(err.contains("Administrator permission"), "got: {err}");
        // installing flag was reset after the failure.
        assert!(!state.lock().unwrap().installing);
        disarm_install();
    }

    #[test]
    fn run_install_validates_path() {
        let _guard = test_lock();
        let (_app, window) = mock_window();
        let state = Mutex::new(InstallState::default());
        crate::test_support::set_elevated_override(Some(true));
        crate::test_support::set_existing_installations(Some(vec![]));

        // Empty path.
        let req = InstallRequest {
            path: String::new(),
            mcp_client_ids: vec![],
            launch_after: false,
            scope: InstallScope::CurrentUser,
        };
        assert!(
            run_install(&window, &state, &req)
                .expect_err("should fail")
                .contains("valid installation directory")
        );

        // Relative path.
        let req = request(Path::new("relative\\path"), InstallScope::CurrentUser);
        assert!(
            run_install(&window, &state, &req)
                .expect_err("should fail")
                .contains("absolute path")
        );

        // Absolute path containing "..".
        #[cfg(windows)]
        let traversal = "C:\\temp\\..\\evil";
        #[cfg(not(windows))]
        let traversal = "/tmp/../evil";
        let req = request(Path::new(traversal), InstallScope::CurrentUser);
        assert!(
            run_install(&window, &state, &req)
                .expect_err("should fail")
                .contains("'..'")
        );

        disarm_install();
    }

    #[test]
    fn run_install_fails_when_zip_missing() {
        let _guard = test_lock();
        let (_app, window) = mock_window();
        let state = Mutex::new(InstallState::default());
        let root = temp_dir("install-nozip");
        arm_successful_install(root.path(), &root.path().join("dest"));
        // Offline: bundled override points at a nonexistent zip.
        // Online: download URL points at a dead port → connection refused.
        crate::test_support::set_bundled_zip(Some(root.path().join("missing.zip")));
        #[cfg(feature = "online")]
        {
            let dead_port = crate::test_support::unused_port();
            crate::test_support::set_download_url(Some(format!(
                "http://127.0.0.1:{dead_port}/app-package.zip"
            )));
        }

        let req = request(&root.path().join("dest"), InstallScope::CurrentUser);
        let err = run_install(&window, &state, &req).expect_err("should fail");
        #[cfg(feature = "online")]
        assert!(err.contains("Failed to start download"), "got: {err}");
        #[cfg(all(feature = "offline", not(feature = "online")))]
        assert!(err.contains("App package not found"), "got: {err}");
        disarm_install();
    }

    /// Accepts both the archive-level and generic zip error phrasing —
    /// factored out so every `||` operand is exercised (the real install
    /// error always satisfies the first operand).
    fn is_zip_error(err: &str) -> bool {
        err.contains("zip archive") || err.contains("zip")
    }

    #[test]
    fn run_install_fails_when_zip_invalid() {
        let _guard = test_lock();
        let (_app, window) = mock_window();
        let state = Mutex::new(InstallState::default());
        let root = temp_dir("install-badzip");
        arm_successful_install(root.path(), &root.path().join("dest"));
        let bad_zip = root.path().join("bad.zip");
        std::fs::write(&bad_zip, b"not a zip...............").unwrap();
        crate::test_support::set_bundled_zip(Some(bad_zip.clone()));
        // Online path downloads the same invalid bytes.
        arm_download_source(&bad_zip);

        let req = request(&root.path().join("dest"), InstallScope::CurrentUser);
        let err = run_install(&window, &state, &req).expect_err("should fail");
        assert!(is_zip_error(&err), "got: {err}");
        // Cover both `||` operands: "zip" alone (left false → right runs)
        // and a complete non-match (both false).
        assert!(is_zip_error("app-package.zip was not found"));
        assert!(!is_zip_error("permission denied"));
        disarm_install();
    }

    #[cfg(windows)]
    #[test]
    fn run_install_fails_when_existing_install_removal_fails() {
        let _guard = test_lock();
        let (_app, window) = mock_window();
        let state = Mutex::new(InstallState::default());
        let root = temp_dir("install-rmfail");
        arm_successful_install(root.path(), &root.path().join("dest"));
        // An existing install in a temp dir (safely removable) — but the
        // Desktop shortcut path contains a DIRECTORY named *.lnk, so
        // shortcuts::remove_shortcuts fails deterministically.
        let old_install = root.path().join("old-install");
        std::fs::create_dir_all(old_install.join("sub")).unwrap();
        std::fs::write(old_install.join("sub").join("f.txt"), b"x").unwrap();
        crate::test_support::set_existing_installations(Some(vec![
            crate::detect::ExistingInstall {
                install_dir: old_install,
                scope: InstallScope::CurrentUser,
            },
        ]));
        // Replace the desktop override root with one containing the bad .lnk.
        let bad_desktop = root.path().join("bad-desktop");
        std::fs::create_dir_all(bad_desktop.join("Android UI MCP Server.lnk")).unwrap();
        crate::test_support::set_shortcut_dirs(Some((bad_desktop, root.path().join("start-menu"))));

        let req = request(&root.path().join("dest"), InstallScope::CurrentUser);
        let err = run_install(&window, &state, &req).expect_err("should fail");
        assert!(err.contains("Desktop shortcut"), "got: {err}");
        disarm_install();
    }

    #[test]
    fn run_install_succeeds_end_to_end() {
        let _guard = test_lock();
        let (_app, window) = mock_window();
        let state = Mutex::new(InstallState::default());
        let root = temp_dir("install-ok");
        let install_dir = root.path().join("dest");
        arm_successful_install(root.path(), &install_dir);
        // Redirect the uninstall self-removal target — irrelevant here but
        // keeps overrides consistent.
        crate::test_support::set_uninstall_dir(Some(root.path().join("uninstall-target")));

        let mut req = request(&install_dir, InstallScope::CurrentUser);
        req.mcp_client_ids = vec![];
        run_install(&window, &state, &req).expect("install should succeed");

        // Zip contents extracted.
        assert!(install_dir.join("Android UI MCP Server.exe").exists());
        #[cfg(windows)]
        {
            // Uninstaller binary copied (the test exe itself).
            assert!(
                install_dir
                    .join("Uninstall Android UI MCP Server.exe")
                    .exists()
            );
            // Registry entry written to the HKCU test key.
            // Shortcuts created under the overridden dirs.
            assert!(
                root.path()
                    .join("desktop")
                    .join("Android UI MCP Server.lnk")
                    .exists()
            );
        }
        // State flag reset.
        assert!(!state.lock().unwrap().installing);

        // Cleanup the test registry key.
        let _ = registry::remove_uninstall_entry(InstallScope::CurrentUser);
        let _ = registry::remove_uninstall_entry(InstallScope::AllUsers);
        crate::test_support::set_uninstall_dir(None);
        disarm_install();
    }

    #[cfg(windows)]
    #[test]
    fn run_install_fails_when_registry_write_fails() {
        let _guard = test_lock();
        let (_app, window) = mock_window();
        let state = Mutex::new(InstallState::default());
        let root = temp_dir("install-regfail");
        let install_dir = root.path().join("dest");
        arm_successful_install(root.path(), &install_dir);
        crate::test_support::arm_registry_write_fail();

        let req = request(&install_dir, InstallScope::CurrentUser);
        let err = run_install(&window, &state, &req).expect_err("should fail");
        assert!(err.contains("registry"), "got: {err}");

        crate::test_support::disarm_registry_write_fail();
        disarm_install();
    }

    #[test]
    fn run_install_succeeds_with_mcp_clients() {
        let _guard = test_lock();
        let (_app, window) = mock_window();
        let state = Mutex::new(InstallState::default());
        let root = temp_dir("install-mcp");
        let install_dir = root.path().join("dest");
        arm_successful_install(root.path(), &install_dir);
        // Redirect client config dirs into the same temp root.
        let appdata = root.path().join("appdata");
        let profile = root.path().join("profile");
        let _ag = crate::test_support::EnvVar::set("APPDATA", &appdata);
        let _pg = crate::test_support::EnvVar::set("USERPROFILE", &profile);
        let _hg = crate::test_support::EnvVar::set("HOME", &profile);

        let mut req = request(&install_dir, InstallScope::CurrentUser);
        req.mcp_client_ids = vec!["cursor".to_string(), "unknown-client".to_string()];
        run_install(&window, &state, &req).expect("install should succeed");

        // Cursor config written under the redirected profile.
        let cursor_cfg = profile.join(".cursor").join("mcp.json");
        assert!(cursor_cfg.exists(), "cursor config missing");
        let content = std::fs::read_to_string(&cursor_cfg).unwrap();
        assert!(content.contains("android-ui-mcp-server"));

        let _ = registry::remove_uninstall_entry(InstallScope::CurrentUser);
        let _ = registry::remove_uninstall_entry(InstallScope::AllUsers);
        disarm_install();
    }

    #[test]
    fn verify_install_dir_writable_probes() {
        let _guard = test_lock();
        let dir = temp_dir("install-writable");
        verify_install_dir_writable(dir.path()).expect("should succeed");
        assert!(!dir.path().join(".android-ui-mcp-write-test").exists());

        // Path through a file → create_dir_all fails.
        let blocker = dir.path().join("blocker");
        std::fs::write(&blocker, b"x").unwrap();
        let err = verify_install_dir_writable(&blocker.join("sub")).expect_err("should fail");
        assert!(
            err.contains("Failed to create install directory"),
            "got: {err}"
        );

        // Probe path is a DIRECTORY → fs::write fails.
        let dir2 = temp_dir("install-writable2");
        std::fs::create_dir_all(dir2.path().join(".android-ui-mcp-write-test")).unwrap();
        let err = verify_install_dir_writable(dir2.path()).expect_err("should fail");
        assert!(err.contains("cannot write"), "got: {err}");
    }

    #[test]
    fn launch_application_handles_missing_exe() {
        let _guard = test_lock();
        let dir = temp_dir("install-launch");
        // No exe present → spawn fails → logged, no panic.
        launch_application(dir.path());
    }

    #[cfg(windows)]
    #[test]
    fn launch_application_spawns_exe() {
        let _guard = test_lock();
        let dir = temp_dir("install-launch-ok");
        // Copy a tiny real exe under the expected name.
        let src = std::env::var_os("SystemRoot")
            .map(|r| PathBuf::from(r).join("System32").join("whoami.exe"))
            .expect("SystemRoot");
        std::fs::copy(&src, dir.path().join("Android UI MCP Server.exe")).unwrap();
        launch_application(dir.path());
        // Give the spawned process a moment — it exits on its own.
        std::thread::sleep(std::time::Duration::from_millis(300));
    }

    /// A poisoned `InstallState` mutex surfaces the lock error instead of
    /// panicking — the first `state.lock()` `map_err` closure runs.
    #[test]
    fn run_install_surfaces_poisoned_state_lock() {
        let _guard = test_lock();
        let (_app, window) = mock_window();
        let state = Mutex::new(InstallState::default());
        // Poison the mutex by panicking while holding the guard.
        let poisoned = std::panic::catch_unwind(|| {
            let _guard = state.lock().unwrap();
            panic!("intentional mutex poison");
        });
        assert!(poisoned.is_err(), "panic should have poisoned the mutex");

        let req = request(Path::new("C:\\temp"), InstallScope::CurrentUser);
        let err = run_install(&window, &state, &req).expect_err("should fail");
        assert!(err.contains("lock"), "got: {err}");
    }

    /// Install dir path goes through an existing FILE →
    /// `verify_install_dir_writable` fails and its `?` propagates.
    #[test]
    fn run_install_fails_when_install_dir_blocked() {
        let _guard = test_lock();
        let (_app, window) = mock_window();
        let state = Mutex::new(InstallState::default());
        let root = temp_dir("install-dirblocked");
        arm_successful_install(root.path(), &root.path().join("dest"));
        let blocker = root.path().join("blocker");
        std::fs::write(&blocker, b"x").unwrap();

        let req = request(&blocker.join("dest"), InstallScope::CurrentUser);
        let err = run_install(&window, &state, &req).expect_err("should fail");
        assert!(err.contains("install directory"), "got: {err}");
        disarm_install();
    }

    /// `get_bundled_zip_path` → None makes the offline `ok_or_else`
    /// produce "Bundled app-package.zip was not found."
    #[cfg(all(feature = "offline", not(feature = "online")))]
    #[test]
    fn run_install_fails_when_bundled_zip_missing() {
        let _guard = test_lock();
        let (_app, window) = mock_window();
        let state = Mutex::new(InstallState::default());
        let root = temp_dir("install-nozip2");
        let install_dir = root.path().join("dest");
        arm_successful_install(root.path(), &install_dir);
        crate::test_support::arm_bundled_zip_missing();

        let req = request(&install_dir, InstallScope::CurrentUser);
        let err = run_install(&window, &state, &req).expect_err("should fail");
        assert!(err.contains("Bundled app-package.zip"), "got: {err}");
        disarm_install();
    }

    /// Under `online`, a download that reports success but leaves no
    /// package file hits the shared `!zip_path.exists()` check — the
    /// offline twin is `run_install_fails_when_bundled_zip_missing`.
    #[cfg(feature = "online")]
    #[test]
    fn run_install_fails_when_download_leaves_no_package() {
        let _guard = test_lock();
        let (_app, window) = mock_window();
        let state = Mutex::new(InstallState::default());
        let root = temp_dir("install-dlnoop");
        let install_dir = root.path().join("dest");
        arm_successful_install(root.path(), &install_dir);
        crate::test_support::arm_download_noop();

        let req = request(&install_dir, InstallScope::CurrentUser);
        let err = run_install(&window, &state, &req).expect_err("should fail");
        crate::test_support::disarm_download_noop();
        assert!(err.contains("App package not found"), "got: {err}");
        disarm_install();
    }

    /// A Desktop `.lnk` path that is a DIRECTORY makes
    /// `create_shortcuts` fail → its `?` propagates.
    #[cfg(windows)]
    #[test]
    fn run_install_fails_when_shortcut_creation_fails() {
        let _guard = test_lock();
        let (_app, window) = mock_window();
        let state = Mutex::new(InstallState::default());
        let root = temp_dir("install-shortcutfail");
        let install_dir = root.path().join("dest");
        arm_successful_install(root.path(), &install_dir);
        let bad_desktop = root.path().join("bad-desktop");
        std::fs::create_dir_all(bad_desktop.join("Android UI MCP Server.lnk")).unwrap();
        crate::test_support::set_shortcut_dirs(Some((bad_desktop, root.path().join("start-menu"))));

        let req = request(&install_dir, InstallScope::CurrentUser);
        let err = run_install(&window, &state, &req).expect_err("should fail");
        assert!(err.contains("shortcut"), "got: {err}");
        disarm_install();
    }

    /// An injected config-serialization failure makes `run_setup` fail →
    /// its `?` propagates (only reached with a non-empty client list).
    #[test]
    fn run_install_fails_when_mcp_setup_fails() {
        let _guard = test_lock();
        let (_app, window) = mock_window();
        let state = Mutex::new(InstallState::default());
        let root = temp_dir("install-setupfail");
        let install_dir = root.path().join("dest");
        arm_successful_install(root.path(), &install_dir);
        crate::test_support::arm_serialize_fail();

        let mut req = request(&install_dir, InstallScope::CurrentUser);
        req.mcp_client_ids = vec!["cursor".to_string()];
        let err = run_install(&window, &state, &req).expect_err("should fail");
        assert!(err.contains("serialize"), "got: {err}");

        crate::test_support::disarm_serialize_fail();
        disarm_install();
    }

    /// `current_exe` failure and an uninstaller destination that is a
    /// DIRECTORY must each surface their own error.
    #[cfg(windows)]
    #[test]
    fn install_uninstaller_and_registry_surfaces_failures() {
        let _guard = test_lock();
        let (_app, window) = mock_window();
        let root = temp_dir("install-uninstfail");
        let install_dir = root.path().join("dest");
        std::fs::create_dir_all(&install_dir).unwrap();

        crate::test_support::arm_current_exe_failure();
        let err =
            install_uninstaller_and_registry(&window, &install_dir, InstallScope::CurrentUser)
                .expect_err("current_exe failure should surface");
        assert!(err.contains("current_exe"), "got: {err}");

        // Uninstaller destination exists as a DIRECTORY → fs::copy fails.
        let dest = install_dir.join("Uninstall Android UI MCP Server.exe");
        std::fs::create_dir_all(&dest).unwrap();
        let err =
            install_uninstaller_and_registry(&window, &install_dir, InstallScope::CurrentUser)
                .expect_err("copy should fail");
        assert!(err.contains("Rust uninstaller"), "got: {err}");
        std::fs::remove_dir_all(&dest).unwrap();
    }

    /// The `current_exe` path override supplies the uninstaller source —
    /// a small stand-in file is copied into the install dir and the
    /// registry entry is written (HKCU test key under `cfg(test)`).
    #[cfg(windows)]
    #[test]
    fn install_uninstaller_uses_current_exe_path_override() {
        let _guard = test_lock();
        let (_app, window) = mock_window();
        let root = temp_dir("install-exeovr");
        let install_dir = root.path().join("dest");
        std::fs::create_dir_all(&install_dir).unwrap();
        let fake_exe = root.path().join("fake-installer.exe");
        std::fs::write(&fake_exe, b"MZ-fake").unwrap();

        crate::test_support::set_current_exe_path(Some(fake_exe));
        let result =
            install_uninstaller_and_registry(&window, &install_dir, InstallScope::CurrentUser);
        crate::test_support::set_current_exe_path(None);
        // The test uninstall key is shared — remove the entry before any
        // assertion so a failure cannot leak InstallLocation into
        // `find_existing_installations` in other tests.
        let _ = registry::remove_uninstall_entry(InstallScope::CurrentUser);
        let _ = registry::remove_uninstall_entry(InstallScope::AllUsers);
        result.expect("copy should succeed");
        assert!(
            install_dir
                .join("Uninstall Android UI MCP Server.exe")
                .exists()
        );
    }

    /// Probe write succeeds but the injected removal failure must surface.
    #[test]
    fn verify_install_dir_writable_surfaces_probe_removal_failure() {
        let _guard = test_lock();
        let dir = temp_dir("install-proberm");
        crate::test_support::arm_probe_remove_fail();
        let err = verify_install_dir_writable(dir.path()).expect_err("should fail");
        assert!(err.contains("write probe"), "got: {err}");
        // The probe file is left behind — clean it up.
        let _ = std::fs::remove_file(dir.path().join(".android-ui-mcp-write-test"));
    }
}
