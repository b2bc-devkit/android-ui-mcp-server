use crate::detect;
use crate::privilege;
use crate::registry;
use crate::scope::InstallScope;
use crate::setup_runner;
use crate::shortcuts;
use std::path::Path;

pub fn run_uninstall(args: &[String]) {
    // Admin rights are needed when a per-machine registry entry exists or
    // the install dir lives under a system location — not merely when a
    // `--scope` arg says so (callers like the tray menu don't pass it).
    let install_dir = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf));
    let needs_admin = detect::has_per_machine_installation()
        || install_dir.as_deref().is_some_and(under_system_dir);
    if needs_admin && !privilege::is_elevated() {
        match privilege::relaunch_uninstaller_elevated(args) {
            Ok(()) => std::process::exit(0),
            Err(error) => {
                eprintln!("Uninstall error: {error}");
                std::process::exit(1);
            }
        }
    }

    if let Err(error) = uninstall() {
        eprintln!("Uninstall error: {error}");
        std::process::exit(1);
    }
    std::process::exit(0);
}

/// `true` when `dir` sits under a system-owned root that requires elevated
/// rights to modify (Program Files / ProgramData on Windows, /opt etc.
/// on Unix).
#[cfg(windows)]
fn under_system_dir(dir: &Path) -> bool {
    let dir_lc = dir.to_string_lossy().to_lowercase();
    ["ProgramFiles", "ProgramFiles(x86)", "ProgramData", "windir"]
        .iter()
        .filter_map(std::env::var_os)
        .any(|root| dir_lc.starts_with(root.to_string_lossy().to_lowercase().as_str()))
}

#[cfg(not(windows))]
fn under_system_dir(dir: &Path) -> bool {
    ["/opt", "/usr", "/usr/local", "/Applications"]
        .iter()
        .any(|root| dir.starts_with(root))
}

fn uninstall() -> Result<(), String> {
    detect::kill_running_instances();
    // Remove shortcuts and registry entries under BOTH scopes — each
    // removal is a no-op when the entry doesn't exist, so callers never
    // need to know which scope the install originally used.
    for scope in [InstallScope::CurrentUser, InstallScope::AllUsers] {
        shortcuts::remove_shortcuts(scope)?;
        registry::remove_uninstall_entry(scope)?;
    }

    // Remove "android-ui-mcp-server" entries from all MCP client config files
    // so clients don't try to spawn a non-existent server after uninstall.
    setup_runner::remove_mcp_configs();

    // Remove the dashboard port file from temp (if present).
    let port_file = std::env::temp_dir().join("android-ui-mcp-server.dashboard-port");
    if port_file.exists() {
        let _ = std::fs::remove_file(&port_file);
    }

    let current_exe =
        std::env::current_exe().map_err(|e| format!("Failed to resolve uninstaller path: {e}"))?;
    let install_dir = current_exe
        .parent()
        .ok_or_else(|| "Failed to resolve installation directory.".to_string())?;
    schedule_install_dir_removal(install_dir)
}

#[cfg(windows)]
fn schedule_install_dir_removal(install_dir: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    let script_path = std::env::temp_dir().join(format!(
        "android-ui-mcp-uninstall-{}.cmd",
        std::process::id()
    ));
    // Escape `%` as `%%` for the batch file context. Inside double quotes in
    // batch, `&`/`|`/`<`/`>` are literal, but `%` is still expanded as a
    // variable reference — a path containing `%APPDATA%` would be substituted.
    let escaped = install_dir.display().to_string().replace('%', "%%");
    // Retry in a loop — killed app processes (and helpers like adb or
    // android-mcp-proxy kept alive by AI clients) take a moment to release
    // their file handles, so a single rmdir can hit a sharing violation.
    let script = format!(
        "@echo off\r\n\
         timeout /t 2 /nobreak >nul\r\n\
         for /l %%i in (1,1,30) do (\r\n\
         \x20 if not exist \"{escaped}\" goto done\r\n\
         \x20 rmdir /s /q \"{escaped}\" >nul 2>nul\r\n\
         \x20 if not exist \"{escaped}\" goto done\r\n\
         \x20 timeout /t 2 /nobreak >nul\r\n\
         )\r\n\
         :done\r\n\
         del /f /q \"%~f0\"\r\n"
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

#[cfg(not(windows))]
fn schedule_install_dir_removal(install_dir: &Path) -> Result<(), String> {
    // On macOS/Linux, spawn a background shell that waits 2 seconds then
    // removes the install directory and the uninstaller itself.
    let script_path = std::env::temp_dir().join(format!(
        "android-ui-mcp-uninstall-{}.sh",
        std::process::id()
    ));
    let script = format!(
        "#!/bin/sh\n\
         sleep 2\n\
         rm -rf \"{}\"\n\
         rm -f -- \"$0\"\n",
        install_dir.display()
    );
    std::fs::write(&script_path, script)
        .map_err(|e| format!("Failed to create self-removal script: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&script_path, std::fs::Permissions::from_mode(0o755));
    }
    std::process::Command::new("sh")
        .arg(&script_path)
        .spawn()
        .map_err(|e| format!("Failed to schedule application removal: {e}"))?;
    Ok(())
}
