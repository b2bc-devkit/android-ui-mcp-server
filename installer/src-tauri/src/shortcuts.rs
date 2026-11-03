//! Shortcut creation — cross-platform.
//!
//! On Windows, creates `.lnk` shortcuts on the Desktop and in the Start Menu
//! via the `windows` crate COM API.
//!
//! On macOS/Linux, creates `.desktop` files (Linux) or symbolic links to the
//! `.app` bundle (macOS) in standard application menu locations.

#[cfg(windows)]
mod windows_impl {
    use crate::scope::InstallScope;
    use std::os::windows::process::CommandExt;
    use std::path::{Path, PathBuf};

    /// Windows process creation flag that prevents a console window from appearing.
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    fn desktop_dir(scope: InstallScope) -> PathBuf {
        match scope {
            InstallScope::CurrentUser => std::env::var_os("USERPROFILE")
                .map_or_else(|| PathBuf::from("C:\\Users\\Public"), PathBuf::from)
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
            InstallScope::AllUsers => {
                PathBuf::from("C:\\ProgramData\\Microsoft\\Windows\\Start Menu\\Programs")
            }
        }
    }

    fn create_lnk(
        shortcut_path: &Path,
        target: &Path,
        arguments: &str,
        icon: &Path,
    ) -> Result<(), String> {
        use std::process::Command;
        let ps_script = format!(
            "$ws = New-Object -ComObject WScript.Shell; \
             $s = $ws.CreateShortcut('{}'); \
             $s.TargetPath = '{}'; \
             $s.Arguments = '{}'; \
             $s.IconLocation = '{}'; \
             $s.Save()",
            shortcut_path.to_string_lossy(),
            target.to_string_lossy(),
            arguments,
            icon.to_string_lossy(),
        );
        let output = Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", &ps_script])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| format!("Failed to launch PowerShell: {e}"))?;
        if !output.status.success() {
            let stderr = crate::console::decode_console_output(&output.stderr);
            return Err(format!("PowerShell failed to create shortcut: {stderr}"));
        }
        Ok(())
    }

    pub(crate) fn create_shortcuts(install_dir: &Path, scope: InstallScope) -> Result<(), String> {
        let exe = install_dir.join("Android UI MCP Server.exe");
        let icon = install_dir.join("Android UI MCP Server.exe");

        let desktop = desktop_dir(scope);
        std::fs::create_dir_all(&desktop)
            .map_err(|e| format!("Failed to create Desktop dir: {e}"))?;
        create_lnk(&desktop.join("Android UI MCP Server.lnk"), &exe, "", &icon)?;

        let start_menu = start_menu_dir(scope).join("Android UI MCP Server");
        std::fs::create_dir_all(&start_menu)
            .map_err(|e| format!("Failed to create Start Menu dir: {e}"))?;
        create_lnk(
            &start_menu.join("Android UI MCP Server.lnk"),
            &exe,
            "",
            &icon,
        )?;
        Ok(())
    }

    pub(crate) fn remove_shortcuts(scope: InstallScope) -> Result<(), String> {
        let desktop_link = desktop_dir(scope).join("Android UI MCP Server.lnk");
        if let Err(error) = std::fs::remove_file(&desktop_link)
            && error.kind() != std::io::ErrorKind::NotFound
        {
            return Err(format!("Failed to remove Desktop shortcut: {error}"));
        }

        let start_menu = start_menu_dir(scope).join("Android UI MCP Server");
        if start_menu.exists() {
            std::fs::remove_dir_all(&start_menu)
                .map_err(|e| format!("Failed to remove Start Menu folder: {e}"))?;
        }
        Ok(())
    }
}

#[cfg(not(windows))]
mod unix_impl {
    use crate::scope::InstallScope;
    use std::path::{Path, PathBuf};

    /// On macOS, returns `~/Applications` (user) or `/Applications` (all users).
    /// On Linux, returns `~/.local/share/applications` (user) or
    /// `/usr/share/applications` (all users).
    fn applications_dir(scope: InstallScope) -> PathBuf {
        match scope {
            InstallScope::CurrentUser => {
                #[cfg(target_os = "macos")]
                {
                    std::env::var_os("HOME")
                        .map_or_else(|| PathBuf::from("/Applications"), PathBuf::from)
                        .join("Applications")
                }
                #[cfg(all(unix, not(target_os = "macos")))]
                {
                    std::env::var_os("HOME")
                        .map_or_else(|| PathBuf::from("/tmp"), PathBuf::from)
                        .join(".local")
                        .join("share")
                        .join("applications")
                }
            }
            InstallScope::AllUsers => {
                #[cfg(target_os = "macos")]
                {
                    PathBuf::from("/Applications")
                }
                #[cfg(all(unix, not(target_os = "macos")))]
                {
                    PathBuf::from("/usr/share/applications")
                }
            }
        }
    }

    /// On macOS, creates a symbolic link to the .app bundle in /Applications.
    /// On Linux, creates a `.desktop` file with the application metadata.
    pub(crate) fn create_shortcuts(install_dir: &Path, scope: InstallScope) -> Result<(), String> {
        let apps_dir = applications_dir(scope);
        std::fs::create_dir_all(&apps_dir)
            .map_err(|e| format!("Failed to create applications dir: {e}"))?;

        #[cfg(target_os = "macos")]
        {
            // On macOS, the install_dir should contain the .app bundle.
            // Create a symlink in the applications directory.
            let app_bundle = install_dir.join("Android UI MCP Server.app");
            let link_path = apps_dir.join("Android UI MCP Server.app");
            if app_bundle.exists() {
                let _ = std::fs::remove_file(&link_path);
                std::os::unix::fs::symlink(&app_bundle, &link_path)
                    .map_err(|e| format!("Failed to create app symlink: {e}"))?;
            }
        }

        #[cfg(all(unix, not(target_os = "macos")))]
        {
            // On Linux, create a .desktop file.
            let exe = install_dir.join("android-ui-mcp-server");
            let desktop_entry = format!(
                "[Desktop Entry]\n\
                 Type=Application\n\
                 Name=Android UI MCP Server\n\
                 Exec={}\n\
                 Path={}\n\
                 Icon=android-ui-mcp-server\n\
                 Categories=Development;\n",
                exe.display(),
                install_dir.display()
            );
            let desktop_path = apps_dir.join("android-ui-mcp-server.desktop");
            std::fs::write(&desktop_path, desktop_entry)
                .map_err(|e| format!("Failed to write .desktop file: {e}"))?;
            // Make it executable.
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ =
                    std::fs::set_permissions(&desktop_path, std::fs::Permissions::from_mode(0o755));
            }
        }

        Ok(())
    }

    /// Removes the shortcut/symlink/.desktop file created by `create_shortcuts`.
    pub(crate) fn remove_shortcuts(scope: InstallScope) -> Result<(), String> {
        let apps_dir = applications_dir(scope);

        #[cfg(target_os = "macos")]
        {
            let link_path = apps_dir.join("Android UI MCP Server.app");
            if let Err(e) = std::fs::remove_file(&link_path) {
                if e.kind() != std::io::ErrorKind::NotFound {
                    return Err(format!("Failed to remove app symlink: {e}"));
                }
            }
        }

        #[cfg(all(unix, not(target_os = "macos")))]
        {
            let desktop_path = apps_dir.join("android-ui-mcp-server.desktop");
            if let Err(e) = std::fs::remove_file(&desktop_path) {
                if e.kind() != std::io::ErrorKind::NotFound {
                    return Err(format!("Failed to remove .desktop file: {e}"));
                }
            }
        }

        Ok(())
    }
}

#[cfg(not(windows))]
pub(crate) use unix_impl::*;
#[cfg(windows)]
pub(crate) use windows_impl::*;
