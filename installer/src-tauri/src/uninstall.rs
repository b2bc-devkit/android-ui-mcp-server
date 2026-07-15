use crate::detect;
use crate::privilege;
use crate::registry;
use crate::scope::InstallScope;
use crate::shortcuts;
use std::os::windows::process::CommandExt;
use std::path::Path;

pub fn run_uninstall(args: &[String]) {
    let scope = InstallScope::from_args(args);
    if scope == InstallScope::AllUsers && !privilege::is_elevated() {
        match privilege::relaunch_uninstaller_elevated(args) {
            Ok(()) => std::process::exit(0),
            Err(error) => {
                eprintln!("Uninstall error: {error}");
                std::process::exit(1);
            }
        }
    }

    if let Err(error) = uninstall(scope) {
        eprintln!("Uninstall error: {error}");
        std::process::exit(1);
    }
    std::process::exit(0);
}

fn uninstall(scope: InstallScope) -> Result<(), String> {
    detect::kill_running_instances();
    shortcuts::remove_shortcuts(scope)?;
    registry::remove_uninstall_entry(scope)?;

    let current_exe =
        std::env::current_exe().map_err(|e| format!("Failed to resolve uninstaller path: {e}"))?;
    let install_dir = current_exe
        .parent()
        .ok_or_else(|| "Failed to resolve installation directory.".to_string())?;
    schedule_install_dir_removal(install_dir)
}

fn schedule_install_dir_removal(install_dir: &Path) -> Result<(), String> {
    let script_path = std::env::temp_dir().join(format!(
        "android-ui-mcp-uninstall-{}.cmd",
        std::process::id()
    ));
    let script = format!(
        "@echo off\r\n\
         timeout /t 2 /nobreak >nul\r\n\
         rmdir /s /q \"{}\"\r\n\
         del /f /q \"%~f0\"\r\n",
        install_dir.display()
    );
    std::fs::write(&script_path, script)
        .map_err(|e| format!("Failed to create self-removal script: {e}"))?;
    std::process::Command::new("cmd.exe")
        .args(["/D", "/C"])
        .arg(&script_path)
        .creation_flags(0x0800_0000)
        .spawn()
        .map_err(|e| format!("Failed to schedule application removal: {e}"))?;
    Ok(())
}
