use crate::scope::InstallScope;
use std::io::ErrorKind;
use std::path::Path;
use winreg::RegKey;
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_WOW64_32KEY, KEY_WOW64_64KEY};

/// Registry path of the app's Windows uninstall entry.
pub const UNINSTALL_KEY: &str =
    "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\com.androidmcp.uiserver";

/// Writes the Windows "Add/Remove Programs" uninstall registry entry.
///
/// # Errors
/// Returns an error when any registry key or value cannot be created.
pub fn write_uninstall_entry(
    install_dir: &Path,
    version: &str,
    publisher: &str,
    scope: InstallScope,
) -> Result<(), String> {
    log::trace!(
        "write_uninstall_entry(install_dir={}, version={version}, scope={scope:?})",
        install_dir.display()
    );
    let uninstaller_path = install_dir.join("Uninstall Android UI MCP Server.exe");
    let display_icon = install_dir
        .join("resources")
        .join("assets")
        .join("icons")
        .join("android-ui-mcp-server.ico");
    let uninstall_string = format!(
        "\"{}\" --uninstall --scope {}",
        uninstaller_path.display(),
        scope.cli_value()
    );
    let quiet_uninstall_string = format!("{uninstall_string} --silent");
    let root = match scope {
        InstallScope::CurrentUser => RegKey::predef(HKEY_CURRENT_USER),
        InstallScope::AllUsers => RegKey::predef(HKEY_LOCAL_MACHINE),
    };
    let (key, _) = root.create_subkey(UNINSTALL_KEY).map_err(|e| {
        log::error!("write_uninstall_entry: failed to create registry key: {e}");
        format!("Failed to create uninstall registry key: {e}")
    })?;

    key.set_value("DisplayName", &"Android UI MCP Server")
        .map_err(|e| {
            log::error!("write_uninstall_entry: failed to set DisplayName: {e}");
            format!("Failed to set DisplayName: {e}")
        })?;
    key.set_value("DisplayVersion", &version).map_err(|e| {
        log::error!("write_uninstall_entry: failed to set DisplayVersion: {e}");
        format!("Failed to set DisplayVersion: {e}")
    })?;
    key.set_value("Publisher", &publisher).map_err(|e| {
        log::error!("write_uninstall_entry: failed to set Publisher: {e}");
        format!("Failed to set Publisher: {e}")
    })?;
    key.set_value("InstallLocation", &install_dir.display().to_string())
        .map_err(|e| {
            log::error!("write_uninstall_entry: failed to set InstallLocation: {e}");
            format!("Failed to set InstallLocation: {e}")
        })?;
    key.set_value("DisplayIcon", &display_icon.display().to_string())
        .map_err(|e| {
            log::error!("write_uninstall_entry: failed to set DisplayIcon: {e}");
            format!("Failed to set DisplayIcon: {e}")
        })?;
    key.set_value("UninstallString", &uninstall_string)
        .map_err(|e| {
            log::error!("write_uninstall_entry: failed to set UninstallString: {e}");
            format!("Failed to set UninstallString: {e}")
        })?;
    key.set_value("QuietUninstallString", &quiet_uninstall_string)
        .map_err(|e| {
            log::error!("write_uninstall_entry: failed to set QuietUninstallString: {e}");
            format!("Failed to set QuietUninstallString: {e}")
        })?;
    key.set_value("InstallScope", &scope.cli_value())
        .map_err(|e| {
            log::error!("write_uninstall_entry: failed to set InstallScope: {e}");
            format!("Failed to set InstallScope: {e}")
        })?;
    key.set_value("InstallerType", &"TauriRust").map_err(|e| {
        log::error!("write_uninstall_entry: failed to set InstallerType: {e}");
        format!("Failed to set InstallerType: {e}")
    })?;
    key.set_value("NoModify", &1u32).map_err(|e| {
        log::error!("write_uninstall_entry: failed to set NoModify: {e}");
        format!("Failed to set NoModify: {e}")
    })?;
    key.set_value("NoRepair", &1u32).map_err(|e| {
        log::error!("write_uninstall_entry: failed to set NoRepair: {e}");
        format!("Failed to set NoRepair: {e}")
    })?;

    log::info!("Uninstall registry entry written for {scope:?}");
    Ok(())
}

/// Removes the app's uninstall registry entry for the given scope.
///
/// # Errors
/// Returns an error when the registry entry cannot be deleted.
pub fn remove_uninstall_entry(scope: InstallScope) -> Result<(), String> {
    log::trace!("remove_uninstall_entry(scope={scope:?})");
    match scope {
        InstallScope::CurrentUser => remove_current_user_entry(),
        InstallScope::AllUsers => remove_all_users_entries(),
    }
}

fn remove_current_user_entry() -> Result<(), String> {
    log::trace!("remove_current_user_entry()");
    match RegKey::predef(HKEY_CURRENT_USER).delete_subkey_all(UNINSTALL_KEY) {
        Ok(()) => {
            log::debug!("remove_current_user_entry: entry removed");
            Ok(())
        }
        Err(error) if error.kind() == ErrorKind::NotFound => {
            log::debug!("remove_current_user_entry: entry not found, nothing to remove");
            Ok(())
        }
        Err(error) => {
            log::error!("remove_current_user_entry: failed to remove entry: {error}");
            Err(format!(
                "Failed to remove current-user uninstall entry: {error}"
            ))
        }
    }
}

fn remove_all_users_entries() -> Result<(), String> {
    log::trace!("remove_all_users_entries()");
    let root = RegKey::predef(HKEY_LOCAL_MACHINE);
    for flags in [KEY_WOW64_64KEY, KEY_WOW64_32KEY] {
        match root.delete_subkey_with_flags(UNINSTALL_KEY, flags) {
            Ok(()) => {}
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => {
                log::error!("remove_all_users_entries: failed to remove entry: {error}");
                return Err(format!(
                    "Failed to remove all-users uninstall entry: {error}"
                ));
            }
        }
    }
    log::debug!("remove_all_users_entries: entries removed");
    Ok(())
}
