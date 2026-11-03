//! Uninstall registry entries — cross-platform.
//!
//! On Windows, writes/removes entries under
//! `HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall` (or HKCU for
//! current-user installs) so the app appears in "Add/Remove Programs".
//!
//! On macOS/Linux, this is a no-op — uninstall entries are not used
//! (macOS uses .app bundles, Linux uses package managers).

#[cfg(windows)]
mod windows_impl {
    use crate::scope::InstallScope;
    use std::io::ErrorKind;
    use std::path::Path;
    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_WOW64_64KEY};

    pub(crate) const UNINSTALL_KEY: &str =
        "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Android UI MCP Server";

    pub(crate) fn write_uninstall_entry(
        install_dir: &Path,
        version: &str,
        publisher: &str,
        scope: InstallScope,
    ) -> Result<(), String> {
        let (root, flags) = match scope {
            InstallScope::CurrentUser => (HKEY_CURRENT_USER, 0),
            InstallScope::AllUsers => (HKEY_LOCAL_MACHINE, KEY_WOW64_64KEY),
        };
        let root = RegKey::predef(root);
        let (key, _) = root
            .create_subkey_with_flags(UNINSTALL_KEY, flags | winreg::enums::KEY_WRITE)
            .map_err(|e| format!("Failed to create uninstall registry key: {e}"))?;

        let uninstaller = install_dir.join("Uninstall Android UI MCP Server.exe");
        let display_icon = install_dir.join("Android UI MCP Server.exe");

        key.set_value("DisplayName", &"Android UI MCP Server")
            .map_err(|e| format!("Failed to set DisplayName: {e}"))?;
        key.set_value("DisplayVersion", &version)
            .map_err(|e| format!("Failed to set DisplayVersion: {e}"))?;
        key.set_value("Publisher", &publisher)
            .map_err(|e| format!("Failed to set Publisher: {e}"))?;
        key.set_value(
            "InstallLocation",
            &install_dir.to_string_lossy().to_string(),
        )
        .map_err(|e| format!("Failed to set InstallLocation: {e}"))?;
        key.set_value(
            "UninstallString",
            &format!(
                "\"{}\" --uninstall --scope {}",
                uninstaller.to_string_lossy(),
                scope.cli_value()
            ),
        )
        .map_err(|e| format!("Failed to set UninstallString: {e}"))?;
        key.set_value("DisplayIcon", &display_icon.to_string_lossy().to_string())
            .map_err(|e| format!("Failed to set DisplayIcon: {e}"))?;
        key.set_value("NoModify", &1u32)
            .map_err(|e| format!("Failed to set NoModify: {e}"))?;
        key.set_value("NoRepair", &1u32)
            .map_err(|e| format!("Failed to set NoRepair: {e}"))?;

        Ok(())
    }

    pub(crate) fn remove_uninstall_entry(scope: InstallScope) -> Result<(), String> {
        let (root, flags) = match scope {
            InstallScope::CurrentUser => (HKEY_CURRENT_USER, 0),
            InstallScope::AllUsers => (HKEY_LOCAL_MACHINE, KEY_WOW64_64KEY),
        };
        let root = RegKey::predef(root);
        match root.delete_subkey_with_flags(UNINSTALL_KEY, flags) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
            Err(e) => Err(format!("Failed to remove uninstall registry entry: {e}")),
        }
    }
}

#[cfg(not(windows))]
mod unix_impl {
    use crate::scope::InstallScope;
    use std::path::Path;

    /// Placeholder constant — unused on non-Windows but kept for API parity.
    #[allow(
        dead_code,
        reason = "kept for API parity with the Windows implementation"
    )]
    pub(crate) const UNINSTALL_KEY: &str = "";

    /// No-op on non-Windows platforms.
    #[allow(
        clippy::unnecessary_wraps,
        clippy::missing_const_for_fn,
        reason = "no-op stub kept for signature parity with the Windows implementation"
    )]
    pub(crate) fn write_uninstall_entry(
        _install_dir: &Path,
        _version: &str,
        _publisher: &str,
        _scope: InstallScope,
    ) -> Result<(), String> {
        Ok(())
    }

    /// No-op on non-Windows platforms.
    #[allow(
        clippy::unnecessary_wraps,
        clippy::missing_const_for_fn,
        reason = "no-op stub kept for signature parity with the Windows implementation"
    )]
    pub(crate) fn remove_uninstall_entry(_scope: InstallScope) -> Result<(), String> {
        Ok(())
    }
}

#[cfg(not(windows))]
pub(crate) use unix_impl::*;
#[cfg(windows)]
pub(crate) use windows_impl::*;
