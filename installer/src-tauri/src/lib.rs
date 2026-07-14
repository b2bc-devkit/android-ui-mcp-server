#![allow(linker_messages)]

mod detect;
#[cfg(feature = "online")]
mod download;
mod extract;
mod install;
mod mcp_clients;
mod privilege;
mod registry;
mod scope;
mod setup_runner;
mod shortcuts;
pub mod uninstall;

use install::{InstallRequest, InstallState};
use scope::InstallScope;
use serde::Serialize;
use std::sync::Mutex;
use tauri::State;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct InstallerContext {
    current_user_path: String,
    all_users_path: String,
    is_elevated: bool,
    cleanup_requires_elevation: bool,
    resume_request: Option<InstallRequest>,
}

#[tauri::command]
fn get_installer_context() -> Result<InstallerContext, String> {
    Ok(InstallerContext {
        current_user_path: InstallScope::CurrentUser
            .default_install_dir()
            .display()
            .to_string(),
        all_users_path: InstallScope::AllUsers
            .default_install_dir()
            .display()
            .to_string(),
        is_elevated: privilege::is_elevated(),
        cleanup_requires_elevation: detect::has_per_machine_installation(),
        resume_request: privilege::take_resume_request()?,
    })
}

#[tauri::command]
fn detect_mcp_clients() -> Vec<mcp_clients::McpClient> {
    mcp_clients::detect_clients()
}

#[tauri::command]
async fn relaunch_elevated(app: tauri::AppHandle, request: InstallRequest) -> Result<(), String> {
    privilege::relaunch_installer_elevated(&request)?;
    app.exit(0);
    Ok(())
}

#[tauri::command]
async fn start_install(
    window: tauri::Window,
    state: State<'_, Mutex<InstallState>>,
    request: InstallRequest,
) -> Result<(), String> {
    install::run_install(&window, state.inner(), &request)
}

#[tauri::command]
fn close_app(app: tauri::AppHandle) {
    app.exit(0);
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    env_logger::init();
    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_dialog::init())
        .manage(Mutex::new(InstallState::default()))
        .invoke_handler(tauri::generate_handler![
            get_installer_context,
            detect_mcp_clients,
            relaunch_elevated,
            start_install,
            close_app,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
