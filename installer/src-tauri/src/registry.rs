use crate::scope::InstallScope;
use std::io::ErrorKind;
use std::path::Path;
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_WOW64_32KEY, KEY_WOW64_64KEY};
use winreg::RegKey;

pub const UNINSTALL_KEY: &str =
    "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\com.androidmcp.uiserver";

pub fn write_uninstall_entry(
    install_dir: &Path,
    version: &str,
    publisher: &str,
    scope: InstallScope,
) -> Result<(), String> {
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
    let (key, _) = root
        .create_subkey(UNINSTALL_KEY)
        .map_err(|e| format!("Failed to create uninstall registry key: {e}"))?;

    let result = (|| {
        key.set_value("DisplayName", &"Android UI MCP Server")
            .map_err(|e| format!("Failed to set DisplayName: {e}"))?;
        key.set_value("DisplayVersion", &version)
            .map_err(|e| format!("Failed to set DisplayVersion: {e}"))?;
        key.set_value("Publisher", &publisher)
            .map_err(|e| format!("Failed to set Publisher: {e}"))?;
        key.set_value("InstallLocation", &install_dir.display().to_string())
            .map_err(|e| format!("Failed to set InstallLocation: {e}"))?;
        key.set_value("DisplayIcon", &display_icon.display().to_string())
            .map_err(|e| format!("Failed to set DisplayIcon: {e}"))?;
        key.set_value("UninstallString", &uninstall_string)
            .map_err(|e| format!("Failed to set UninstallString: {e}"))?;
        key.set_value("QuietUninstallString", &quiet_uninstall_string)
            .map_err(|e| format!("Failed to set QuietUninstallString: {e}"))?;
        key.set_value("InstallScope", &scope.cli_value())
            .map_err(|e| format!("Failed to set InstallScope: {e}"))?;
        key.set_value("InstallerType", &"TauriRust")
            .map_err(|e| format!("Failed to set InstallerType: {e}"))?;
        key.set_value("NoModify", &1u32)
            .map_err(|e| format!("Failed to set NoModify: {e}"))?;
        key.set_value("NoRepair", &1u32)
            .map_err(|e| format!("Failed to set NoRepair: {e}"))?;
        Ok::<(), String>(())
    })();

    if result.is_err() {
        // Clean up the partially-written registry key to avoid orphaned entries.
        let _ = root.delete_subkey_all(UNINSTALL_KEY);
        return result;
    }

    log::info!("Uninstall registry entry written for {scope:?}");
    Ok(())
}

pub fn remove_uninstall_entry(scope: InstallScope) -> Result<(), String> {
    match scope {
        InstallScope::CurrentUser => remove_current_user_entry(),
        InstallScope::AllUsers => remove_all_users_entries(),
    }
}

fn remove_current_user_entry() -> Result<(), String> {
    match RegKey::predef(HKEY_CURRENT_USER).delete_subkey_all(UNINSTALL_KEY) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        Err(error) => Err(format!(
            "Failed to remove current-user uninstall entry: {error}"
        )),
    }
}

fn remove_all_users_entries() -> Result<(), String> {
    let root = RegKey::predef(HKEY_LOCAL_MACHINE);
    for flags in [KEY_WOW64_64KEY, KEY_WOW64_32KEY] {
        // Open the parent key with WOW64 flags, then recursively delete.
        // delete_subkey_with_flags doesn't recurse, so we open with flags
        // and use delete_subkey_all on the opened parent.
        match root.open_subkey_with_flags("", flags) {
            Ok(handle) => match handle.delete_subkey_all(UNINSTALL_KEY) {
                Ok(()) => {}
                Err(error) if error.kind() == ErrorKind::NotFound => {}
                Err(error) => {
                    return Err(format!(
                        "Failed to remove all-users uninstall entry: {error}"
                    ));
                }
            },
            Err(_) => {
                // Try direct delete as fallback
                match root.delete_subkey_with_flags(UNINSTALL_KEY, flags) {
                    Ok(()) => {}
                    Err(error) if error.kind() == ErrorKind::NotFound => {}
                    Err(error) => {
                        return Err(format!(
                            "Failed to remove all-users uninstall entry: {error}"
                        ));
                    }
                }
            }
        }
    }
    Ok(())
}
