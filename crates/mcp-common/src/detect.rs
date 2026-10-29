use std::path::PathBuf;

use crate::scope::InstallScope;

#[derive(Clone, Debug)]
/// An existing installation of the application found on this machine.
pub struct ExistingInstall {
    /// Directory where the application is installed.
    pub install_dir: PathBuf,
    /// Install scope the entry was found under.
    pub scope: InstallScope,
}

#[cfg(windows)]
mod imp {
    use std::collections::HashSet;
    use std::path::{Path, PathBuf};

    use winreg::enums::{
        HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_32KEY, KEY_WOW64_64KEY,
    };
    use winreg::{HKEY, RegKey};

    use super::{ExistingInstall, InstallScope};
    use crate::registry;
    use crate::shortcuts;

    /// Force-kills any running application processes.
    pub fn kill_running_instances() {
        log::trace!("kill_running_instances()");
        let _ = crate::process::silent_command("taskkill")
            .args(["/F", "/IM", "Android UI MCP Server.exe"])
            .output();
    }

    /// Finds existing installations via uninstall-registry entries and well-known directories.
    pub fn find_existing_installations() -> Vec<ExistingInstall> {
        log::trace!("find_existing_installations()");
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

    /// Stops running instances and removes all found installations.
    ///
    /// # Errors
    /// Returns an error when an installation directory, registry entry, or shortcut cannot be removed.
    pub fn remove_existing_installations() -> Result<Vec<String>, String> {
        log::trace!("remove_existing_installations()");
        let mut messages = vec!["Checking for existing installations...".to_string()];
        kill_running_instances();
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
        log::trace!("remove_install_dir({})", install_dir.display());
        if !install_dir.exists() {
            log::debug!("remove_install_dir: directory does not exist, nothing to remove");
            return Ok(());
        }

        let current_exe = std::env::current_exe().map_err(|e| {
            log::error!("remove_install_dir: failed to resolve running installer path: {e}");
            format!("Failed to resolve the running installer path: {e}")
        })?;
        if current_exe.starts_with(install_dir) {
            log::error!(
                "remove_install_dir: cannot remove {} — installer is running from that directory",
                install_dir.display()
            );
            return Err(format!(
                "Cannot remove {} because the installer is running from that directory.",
                install_dir.display()
            ));
        }

        std::fs::remove_dir_all(install_dir).map_err(|e| {
            log::error!(
                "remove_install_dir: failed to remove {}: {e}",
                install_dir.display()
            );
            format!(
                "Failed to remove existing installation at {}: {e}",
                install_dir.display()
            )
        })
    }
}

#[cfg(not(windows))]
mod imp {
    use super::ExistingInstall;

    /// Force-kills any running application processes (no-op on non-Windows).
    pub const fn kill_running_instances() {}

    /// Finds existing installations (always empty on non-Windows).
    pub const fn find_existing_installations() -> Vec<ExistingInstall> {
        Vec::new()
    }

    /// Stops running instances and removes all found installations.
    ///
    /// # Errors
    /// Never fails on non-Windows platforms.
    pub fn remove_existing_installations() -> Result<Vec<String>, String> {
        log::trace!("remove_existing_installations() (non-Windows)");
        Ok(vec![
            "Checking for existing installations...".to_string(),
            "  Non-Windows platform: no installation detection performed.".to_string(),
        ])
    }
}

pub use imp::*;

/// Returns `true` when an all-users (per-machine) installation exists.
pub fn has_per_machine_installation() -> bool {
    log::trace!("has_per_machine_installation()");
    find_existing_installations()
        .iter()
        .any(|install| install.scope == InstallScope::AllUsers)
}
