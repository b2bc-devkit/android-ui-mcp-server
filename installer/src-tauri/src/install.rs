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
use tauri::{Emitter, Window};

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

pub(crate) fn run_install(
    window: &Window,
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
    if let Ok(mut state) = state.lock() {
        state.installing = false;
    }
    if let Err(error) = &result {
        emit_error_progress(window, "failed", error);
    }
    result
}

pub(crate) fn requires_elevation(request: &InstallRequest) -> bool {
    request.scope == InstallScope::AllUsers || detect::has_per_machine_installation()
}

fn run_install_inner(window: &Window, request: &InstallRequest) -> Result<(), String> {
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
    #[cfg(feature = "offline")]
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
        download::download_app_package(&temp_zip, window).map_err(|e| e.to_string())?;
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
fn install_uninstaller_and_registry(
    window: &Window,
    install_dir: &Path,
    scope: InstallScope,
) -> Result<(), String> {
    emit_progress(window, "finalizing", 100, "Installing Rust uninstaller...");
    #[cfg(windows)]
    {
        let uninstaller_dest = install_dir.join("Uninstall Android UI MCP Server.exe");
        std::fs::copy(
            std::env::current_exe().map_err(|e| e.to_string())?,
            &uninstaller_dest,
        )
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
    std::fs::remove_file(probe)
        .map_err(|e| format!("Failed to remove installation write probe: {e}"))
}

pub(crate) fn launch_application(install_dir: &Path) {
    // After the Tauri migration, the installed app is a single Tauri binary
    // (no Electron launcher.cjs). Just spawn the exe directly.
    #[cfg(windows)]
    let exe_name = "Android UI MCP Server.exe";
    #[cfg(target_os = "macos")]
    let exe_name = "Android UI MCP Server.app/Contents/MacOS/Android UI MCP Server";
    #[cfg(all(unix, not(target_os = "macos")))]
    let exe_name = "android-ui-mcp-server";

    let exe_path = install_dir.join(exe_name);
    let mut cmd = std::process::Command::new(&exe_path);
    // NOTE: do not set `current_dir` to the install dir — the launched app
    // would hold a working-directory handle on it, so a later reinstall
    // could not delete the directory while the app runs.
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW — prevent console flash
    match cmd.spawn() {
        Ok(_) => log::info!("Launched application: {}", exe_path.display()),
        Err(e) => log::error!("Failed to launch application {}: {}", exe_path.display(), e),
    }
}

fn emit_progress(window: &Window, phase: &str, percent: u64, message: &str) {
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
fn emit_error_progress(window: &Window, phase: &str, message: &str) {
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

fn emit_payload(window: &Window, payload: ProgressPayload) {
    let _ = window.emit("install-progress", payload);
}
