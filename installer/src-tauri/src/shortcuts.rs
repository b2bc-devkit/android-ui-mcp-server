use crate::scope::InstallScope;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};

/// Windows process creation flag that prevents a console window from appearing.
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn desktop_dir(scope: InstallScope) -> PathBuf {
    match scope {
        InstallScope::CurrentUser => std::env::var_os("USERPROFILE")
            .map_or_else(
                // Fallback: derive from APPDATA (Roaming) → parent (Roaming) → parent (AppData) → parent (username)
                || {
                    std::env::var_os("APPDATA")
                        .and_then(|p| {
                            PathBuf::from(p)
                                .parent()
                                .and_then(|p| p.parent())
                                .map(std::path::Path::to_path_buf)
                        })
                        .unwrap_or_else(|| PathBuf::from("C:\\Users\\Default"))
                },
                PathBuf::from,
            )
            .join("Desktop"),
        InstallScope::AllUsers => std::env::var_os("PUBLIC")
            .map_or_else(|| PathBuf::from("C:\\Users\\Public"), PathBuf::from)
            .join("Desktop"),
    }
}

fn start_menu_dir(scope: InstallScope) -> PathBuf {
    match scope {
        InstallScope::CurrentUser => std::env::var_os("APPDATA")
            .map_or_else(
                || PathBuf::from("C:\\Users\\Default\\AppData\\Roaming"),
                PathBuf::from,
            )
            .join("Microsoft")
            .join("Windows")
            .join("Start Menu")
            .join("Programs"),
        InstallScope::AllUsers => std::env::var_os("PROGRAMDATA")
            .map_or_else(|| PathBuf::from("C:\\ProgramData"), PathBuf::from)
            .join("Microsoft")
            .join("Windows")
            .join("Start Menu")
            .join("Programs"),
    }
}

fn create_lnk(
    lnk_path: &Path,
    target: &Path,
    arguments: &str,
    icon_path: &Path,
) -> Result<(), String> {
    let escape = |value: &str| value.replace('\'', "''");
    let target_string = target.display().to_string();
    let script = format!(
        "$ws = New-Object -ComObject WScript.Shell\n\
         $shortcut = $ws.CreateShortcut('{}')\n\
         $shortcut.TargetPath = '{}'\n\
         $shortcut.Arguments = '{}'\n\
         $shortcut.IconLocation = '{}'\n\
         $shortcut.WorkingDirectory = '{}'\n\
         $shortcut.Save()",
        escape(&lnk_path.display().to_string()),
        escape(&target_string),
        escape(arguments),
        escape(&icon_path.display().to_string()),
        escape(
            &target
                .parent()
                .map(|path| path.display().to_string())
                .unwrap_or_default()
        ),
    );
    let output = std::process::Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("Failed to run PowerShell for shortcut creation: {e}"))?;

    if output.status.success() {
        Ok(())
    } else {
        Err(format!(
            "Failed to create shortcut: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    }
}

pub fn create_shortcuts(install_dir: &Path, scope: InstallScope) -> Result<(), String> {
    let exe_path = install_dir.join("Android UI MCP Server.exe");
    // After the Tauri migration, the installed app is a single Tauri binary
    // (no Electron launcher.cjs). The shortcut points directly at the exe
    // with no arguments. The icon path matches registry.rs (no app.asar.unpacked).
    let icon_path = install_dir
        .join("resources")
        .join("assets")
        .join("icons")
        .join("android-ui-mcp-server.ico");

    let desktop = desktop_dir(scope);
    std::fs::create_dir_all(&desktop)
        .map_err(|e| format!("Failed to create Desktop shortcut directory: {e}"))?;
    create_lnk(
        &desktop.join("Android UI MCP Server.lnk"),
        &exe_path,
        "",
        &icon_path,
    )?;

    let start_menu = start_menu_dir(scope).join("Android UI MCP Server");
    std::fs::create_dir_all(&start_menu)
        .map_err(|e| format!("Failed to create Start Menu folder: {e}"))?;
    create_lnk(
        &start_menu.join("Android UI MCP Server.lnk"),
        &exe_path,
        "",
        &icon_path,
    )
}

pub fn remove_shortcuts(scope: InstallScope) -> Result<(), String> {
    let desktop_link = desktop_dir(scope).join("Android UI MCP Server.lnk");
    if let Err(error) = std::fs::remove_file(&desktop_link) {
        if error.kind() != std::io::ErrorKind::NotFound {
            return Err(format!("Failed to remove Desktop shortcut: {error}"));
        }
    }

    let start_menu = start_menu_dir(scope).join("Android UI MCP Server");
    if let Err(error) = std::fs::remove_dir_all(&start_menu) {
        if error.kind() != std::io::ErrorKind::NotFound {
            return Err(format!("Failed to remove Start Menu shortcuts: {error}"));
        }
    }
    Ok(())
}
