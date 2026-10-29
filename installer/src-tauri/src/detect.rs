use crate::scope::InstallScope;
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub(crate) struct ExistingInstall {
    pub(crate) install_dir: PathBuf,
    pub(crate) scope: InstallScope,
}

#[cfg(windows)]
mod windows_impl {
    use super::ExistingInstall;
    use crate::registry;
    use crate::scope::InstallScope;
    use crate::shortcuts;
    use std::collections::HashSet;
    use std::os::windows::process::CommandExt;
    use std::path::{Path, PathBuf};
    use winreg::enums::{
        HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_32KEY, KEY_WOW64_64KEY,
    };
    use winreg::{HKEY, RegKey};

    /// Windows process creation flag that prevents a console window from appearing.
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    pub(crate) fn kill_running_instances() {
        // Kill the main app and any uninstaller instances that might be holding file handles.
        for exe in [
            "Android UI MCP Server.exe",
            "Uninstall Android UI MCP Server.exe",
        ] {
            let _ = std::process::Command::new("taskkill")
                .args(["/F", "/IM", exe])
                .creation_flags(CREATE_NO_WINDOW)
                .output();
        }
    }

    pub(crate) fn find_existing_installations() -> Vec<ExistingInstall> {
        let mut found = Vec::new();
        check_registry_view(
            HKEY_CURRENT_USER,
            KEY_READ,
            InstallScope::CurrentUser,
            &mut found,
        );
        check_registry_view(
            HKEY_LOCAL_MACHINE,
            KEY_READ | KEY_WOW64_64KEY,
            InstallScope::AllUsers,
            &mut found,
        );
        check_registry_view(
            HKEY_LOCAL_MACHINE,
            KEY_READ | KEY_WOW64_32KEY,
            InstallScope::AllUsers,
            &mut found,
        );

        for (install_dir, scope) in fallback_install_dirs() {
            if install_dir.exists() {
                found.push(ExistingInstall { install_dir, scope });
            }
        }

        let mut seen = HashSet::new();
        found.retain(|install| {
            seen.insert(
                install
                    .install_dir
                    .to_string_lossy()
                    .trim_end_matches(['\\', '/'])
                    .to_ascii_lowercase(),
            )
        });
        found
    }

    pub(crate) fn has_per_machine_installation() -> bool {
        find_existing_installations()
            .iter()
            .any(|install| install.scope == InstallScope::AllUsers)
    }

    pub(crate) fn remove_existing_installations() -> Result<Vec<String>, String> {
        let mut messages = vec!["Checking for existing installations...".to_string()];
        kill_running_instances();
        // Give the OS time to release file handles after taskkill.
        std::thread::sleep(std::time::Duration::from_secs(2));
        messages.push("  Stopped running application processes.".to_string());

        let existing = find_existing_installations();
        if existing.is_empty() {
            messages.push("  No existing installations found.".to_string());
            return Ok(messages);
        }

        messages.push(format!(
            "  Found {} existing installation(s). Removing application files directly...",
            existing.len()
        ));

        for install in existing {
            remove_install_dir(&install.install_dir)?;
            registry::remove_uninstall_entry(install.scope)?;
            shortcuts::remove_shortcuts(install.scope)?;
            messages.push(format!("  Removed: {}", install.install_dir.display()));
        }

        messages.push("  Existing installation data removed.".to_string());
        Ok(messages)
    }

    fn check_registry_view(
        root: HKEY,
        flags: u32,
        scope: InstallScope,
        found: &mut Vec<ExistingInstall>,
    ) {
        let root = RegKey::predef(root);
        let Ok(key) = root.open_subkey_with_flags(registry::UNINSTALL_KEY, flags) else {
            return;
        };

        if let Ok(location) = key.get_value::<String, _>("InstallLocation") {
            let install_dir = PathBuf::from(location.trim_matches('"'));
            if !install_dir.as_os_str().is_empty() {
                found.push(ExistingInstall { install_dir, scope });
            }
        }
    }

    fn fallback_install_dirs() -> Vec<(PathBuf, InstallScope)> {
        vec![
            (
                InstallScope::CurrentUser.default_install_dir(),
                InstallScope::CurrentUser,
            ),
            (
                InstallScope::AllUsers.default_install_dir(),
                InstallScope::AllUsers,
            ),
            (
                std::env::var_os("ProgramFiles(x86)")
                    .map_or_else(|| PathBuf::from("C:\\Program Files (x86)"), PathBuf::from)
                    .join("Android UI MCP Server"),
                InstallScope::AllUsers,
            ),
        ]
    }

    fn remove_install_dir(install_dir: &Path) -> Result<(), String> {
        if !install_dir.exists() {
            return Ok(());
        }

        let current_exe = std::env::current_exe()
            .map_err(|e| format!("Failed to resolve the running installer path: {e}"))?;
        if current_exe.starts_with(install_dir) {
            return Err(format!(
                "Cannot remove {} because the installer is running from that directory.",
                install_dir.display()
            ));
        }

        // Try std::fs::remove_dir_all first (fast, no shell).
        if std::fs::remove_dir_all(install_dir).is_ok() {
            return Ok(());
        }

        // Retry with delays — file handles may still be releasing after taskkill.
        for _ in 0..3 {
            std::thread::sleep(std::time::Duration::from_secs(1));
            if std::fs::remove_dir_all(install_dir).is_ok() {
                return Ok(());
            }
        }

        // Fallback: `rd /s /q` handles read-only files and nested dirs better on Windows.
        let output = std::process::Command::new("cmd")
            .args(["/C", "rd", "/S", "/Q"])
            .arg(install_dir)
            .creation_flags(CREATE_NO_WINDOW)
            .output();
        match output {
            Ok(result) if result.status.success() => Ok(()),
            Ok(result) => {
                let stderr = String::from_utf8_lossy(&result.stderr);
                Err(format!(
                    "Failed to remove existing installation at {}: {stderr}",
                    install_dir.display()
                ))
            }
            Err(e) => Err(format!(
                "Failed to invoke rd /S /Q for {}: {e}",
                install_dir.display()
            )),
        }
    }
}

#[cfg(not(windows))]
mod unix_impl {
    use super::ExistingInstall;
    use crate::scope::InstallScope;
    use std::path::{Path, PathBuf};

    pub(crate) fn kill_running_instances() {
        // On macOS/Linux, kill by process name (pkill).
        for exe in ["Android UI MCP Server", "android-ui-mcp-server"] {
            let _ = std::process::Command::new("pkill")
                .args(["-f", exe])
                .output();
        }
    }

    pub(crate) fn find_existing_installations() -> Vec<ExistingInstall> {
        let mut found = Vec::new();
        for (install_dir, scope) in fallback_install_dirs() {
            if install_dir.exists() {
                found.push(ExistingInstall { install_dir, scope });
            }
        }
        found
    }

    pub(crate) fn has_per_machine_installation() -> bool {
        find_existing_installations()
            .iter()
            .any(|install| install.scope == InstallScope::AllUsers)
    }

    pub(crate) fn remove_existing_installations() -> Result<Vec<String>, String> {
        let mut messages = vec!["Checking for existing installations...".to_string()];
        kill_running_instances();
        std::thread::sleep(std::time::Duration::from_secs(1));
        messages.push("  Stopped running application processes.".to_string());

        let existing = find_existing_installations();
        if existing.is_empty() {
            messages.push("  No existing installations found.".to_string());
            return Ok(messages);
        }

        messages.push(format!(
            "  Found {} existing installation(s). Removing application files directly...",
            existing.len()
        ));

        for install in existing {
            remove_install_dir(&install.install_dir)?;
            messages.push(format!("  Removed: {}", install.install_dir.display()));
        }

        messages.push("  Existing installation data removed.".to_string());
        Ok(messages)
    }

    fn fallback_install_dirs() -> Vec<(PathBuf, InstallScope)> {
        vec![
            (
                InstallScope::CurrentUser.default_install_dir(),
                InstallScope::CurrentUser,
            ),
            (
                InstallScope::AllUsers.default_install_dir(),
                InstallScope::AllUsers,
            ),
        ]
    }

    fn remove_install_dir(install_dir: &Path) -> Result<(), String> {
        if !install_dir.exists() {
            return Ok(());
        }

        let current_exe = std::env::current_exe()
            .map_err(|e| format!("Failed to resolve the running installer path: {e}"))?;
        if current_exe.starts_with(install_dir) {
            return Err(format!(
                "Cannot remove {} because the installer is running from that directory.",
                install_dir.display()
            ));
        }

        if std::fs::remove_dir_all(install_dir).is_ok() {
            return Ok(());
        }

        // Fallback: `rm -rf` for stubborn files.
        let output = std::process::Command::new("rm")
            .args(["-rf"])
            .arg(install_dir)
            .output();
        match output {
            Ok(result) if result.status.success() => Ok(()),
            Ok(result) => {
                let stderr = String::from_utf8_lossy(&result.stderr);
                Err(format!(
                    "Failed to remove existing installation at {}: {stderr}",
                    install_dir.display()
                ))
            }
            Err(e) => Err(format!(
                "Failed to invoke rm -rf for {}: {e}",
                install_dir.display()
            )),
        }
    }
}

#[cfg(not(windows))]
pub(crate) use unix_impl::*;
#[cfg(windows)]
pub(crate) use windows_impl::*;
