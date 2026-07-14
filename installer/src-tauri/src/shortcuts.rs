use crate::scope::InstallScope;
use std::path::{Path, PathBuf};

fn desktop_dir(scope: InstallScope) -> PathBuf {
    match scope {
        InstallScope::CurrentUser => std::env::var_os("USERPROFILE")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("C:\\Users\\Public"))
            .join("Desktop"),
        InstallScope::AllUsers => std::env::var_os("PUBLIC")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("C:\\Users\\Public"))
            .join("Desktop"),
    }
}

fn start_menu_dir(scope: InstallScope) -> PathBuf {
    match scope {
        InstallScope::CurrentUser => std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("C:\\Users\\Default\\AppData\\Roaming"))
            .join("Microsoft")
            .join("Windows")
            .join("Start Menu")
            .join("Programs"),
        InstallScope::AllUsers => std::env::var_os("PROGRAMDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("C:\\ProgramData"))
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
    let launcher_path = install_dir
        .join("resources")
        .join("app.asar.unpacked")
        .join("electron")
        .join("launcher.cjs");
    let icon_path = install_dir
        .join("resources")
        .join("app.asar.unpacked")
        .join("assets")
        .join("icons")
        .join("android-ui-mcp-server.ico");
    let launcher_arguments = format!("\"{}\"", launcher_path.display());

    let desktop = desktop_dir(scope);
    std::fs::create_dir_all(&desktop)
        .map_err(|e| format!("Failed to create Desktop shortcut directory: {e}"))?;
    create_lnk(
        &desktop.join("Android UI MCP Server.lnk"),
        &exe_path,
        &launcher_arguments,
        &icon_path,
    )?;

    let start_menu = start_menu_dir(scope).join("Android UI MCP Server");
    std::fs::create_dir_all(&start_menu)
        .map_err(|e| format!("Failed to create Start Menu folder: {e}"))?;
    create_lnk(
        &start_menu.join("Android UI MCP Server.lnk"),
        &exe_path,
        &launcher_arguments,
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
