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
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::{Emitter, Window};

#[derive(Default)]
pub struct InstallState {
    pub installing: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallRequest {
    pub path: String,
    pub mcp_client_ids: Vec<String>,
    pub launch_after: bool,
    pub scope: InstallScope,
}

#[derive(Clone, Serialize)]
struct ProgressPayload {
    phase: String,
    percent: u64,
    message: String,
    error: bool,
}

pub fn run_install(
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
        emit_progress(window, "failed", 0, error, true);
    }
    result
}

pub fn requires_elevation(request: &InstallRequest) -> bool {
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

    emit_progress(window, "preparing", 0, "Preparing installation...", false);
    for message in detect::remove_existing_installations()? {
        emit_progress(window, "preparing", 0, &message, false);
    }
    verify_install_dir_writable(&install_dir)?;

    emit_progress(
        window,
        "preparing",
        5,
        "Locating application package...",
        false,
    );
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
            false,
        );
        let temp_zip = std::env::temp_dir().join("android-mcp-app-package.zip");
        download::download_app_package(&temp_zip, window).map_err(|e| e.to_string())?;
        temp_zip
    };

    if !zip_path.exists() {
        return Err(format!("App package not found: {}", zip_path.display()));
    }

    emit_progress(
        window,
        "extracting",
        10,
        "Extracting application files...",
        false,
    );
    extract::extract_zip(&zip_path, &install_dir, window)?;

    emit_progress(
        window,
        "configuring",
        100,
        "Configuring MCP clients...",
        false,
    );
    if !request.mcp_client_ids.is_empty() {
        setup_runner::run_setup(&install_dir, &request.mcp_client_ids)
            .map_err(|e| e.to_string())?;
    }
    emit_progress(window, "configuring", 100, "MCP clients configured.", false);

    emit_progress(window, "finalizing", 100, "Creating shortcuts...", false);
    shortcuts::create_shortcuts(&install_dir, request.scope)?;

    emit_progress(
        window,
        "finalizing",
        100,
        "Installing Rust uninstaller...",
        false,
    );
    let uninstaller_dest = install_dir.join("Uninstall Android UI MCP Server.exe");
    std::fs::copy(
        std::env::current_exe().map_err(|e| e.to_string())?,
        &uninstaller_dest,
    )
    .map_err(|e| format!("Failed to install the Rust uninstaller: {e}"))?;

    emit_progress(
        window,
        "finalizing",
        100,
        "Writing registry entries...",
        false,
    );
    registry::write_uninstall_entry(&install_dir, "2.0.0", "Marcin Uliasz", request.scope)?;

    if request.launch_after {
        emit_progress(window, "finalizing", 100, "Launching application...", false);
        launch_application(&install_dir);
    }

    emit_progress(
        window,
        "done",
        100,
        "Installation completed successfully!",
        false,
    );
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

fn launch_application(install_dir: &Path) {
    let exe_path = install_dir.join("Android UI MCP Server.exe");
    let launcher_path = install_dir
        .join("resources")
        .join("app.asar.unpacked")
        .join("electron")
        .join("launcher.cjs");
    let _ = std::process::Command::new(exe_path)
        .arg(launcher_path)
        .spawn();
}

fn emit_progress(window: &Window, phase: &str, percent: u64, message: &str, error: bool) {
    let _ = window.emit(
        "install-progress",
        ProgressPayload {
            phase: phase.to_string(),
            percent,
            message: message.to_string(),
            error,
        },
    );
}
