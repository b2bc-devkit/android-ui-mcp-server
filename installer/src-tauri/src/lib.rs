#![allow(linker_messages)]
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
    clippy::struct_excessive_bools
)]

mod adb;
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
use std::sync::{Arc, Mutex};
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
fn check_adb() -> Result<adb::AdbCheckResult, String> {
    Ok(adb::check_adb())
}

#[tauri::command]
async fn download_adb(window: tauri::Window) -> Result<String, String> {
    let window = window.clone();
    tauri::async_runtime::spawn_blocking(move || adb::download_adb(&window))
        .await
        .map_err(|e| format!("ADB download task panicked: {e}"))?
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
    state: State<'_, Arc<Mutex<InstallState>>>,
    request: InstallRequest,
) -> Result<(), String> {
    // run_install does blocking I/O (zip extraction, file copies, registry
    // writes, possibly a download). Run it in spawn_blocking so we don't
    // stall Tauri's async runtime (which would freeze the installer UI).
    let window = window.clone();
    let state = Arc::clone(state.inner());
    tauri::async_runtime::spawn_blocking(move || install::run_install(&window, &state, &request))
        .await
        .map_err(|e| format!("Install task panicked: {e}"))?
}

#[tauri::command]
fn close_app(app: tauri::AppHandle) {
    app.exit(0);
}

#[tauri::command]
#[allow(clippy::unnecessary_wraps)]
fn launch_app(install_path: String) -> Result<(), String> {
    install::launch_application(&std::path::PathBuf::from(install_path));
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    env_logger::init();
    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_dialog::init())
        .manage(Arc::new(Mutex::new(InstallState::default())))
        .invoke_handler(tauri::generate_handler![
            get_installer_context,
            detect_mcp_clients,
            check_adb,
            download_adb,
            relaunch_elevated,
            start_install,
            close_app,
            launch_app,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
