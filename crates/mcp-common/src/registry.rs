use crate::scope::InstallScope;
use std::io::{self, ErrorKind};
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
    let install_location = install_dir.display().to_string();
    let display_icon_location = display_icon.display().to_string();
    let root = match scope {
        InstallScope::CurrentUser => RegKey::predef(HKEY_CURRENT_USER),
        InstallScope::AllUsers => RegKey::predef(HKEY_LOCAL_MACHINE),
    };
    let (key, _) = root
        .create_subkey(UNINSTALL_KEY)
        .map_err(create_key_error)?;

    for (name, value) in [
        ("DisplayName", "Android UI MCP Server"),
        ("DisplayVersion", version),
        ("Publisher", publisher),
        ("InstallLocation", install_location.as_str()),
        ("DisplayIcon", display_icon_location.as_str()),
        ("UninstallString", uninstall_string.as_str()),
        ("QuietUninstallString", quiet_uninstall_string.as_str()),
        ("InstallScope", scope.cli_value()),
        ("InstallerType", "TauriRust"),
    ] {
        set_str(&key, name, value)?;
    }
    for (name, value) in [("NoModify", 1), ("NoRepair", 1)] {
        set_u32(&key, name, value)?;
    }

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

/// Maps a `create_subkey` failure to the user-facing error message.
fn create_key_error(error: io::Error) -> String {
    log::error!("write_uninstall_entry: failed to create registry key: {error}");
    format!("Failed to create uninstall registry key: {error}")
}

/// Maps a `set_value` failure to the user-facing error message. The registry
/// value name is interpolated so the wording matches the previous
/// per-value messages exactly (e.g. `Failed to set DisplayName: …`).
fn set_value_error(name: &str, error: io::Error) -> String {
    log::error!("write_uninstall_entry: failed to set {name}: {error}");
    format!("Failed to set {name}: {error}")
}

fn set_str(key: &RegKey, name: &str, value: &str) -> Result<(), String> {
    match write_reg_value(key, name, &value) {
        Ok(()) => Ok(()),
        Err(error) => Err(set_value_error(name, error)),
    }
}

fn set_u32(key: &RegKey, name: &str, value: u32) -> Result<(), String> {
    write_reg_value(key, name, &value).map_err(|e| set_value_error(name, e))
}

/// Funnels every registry `set_value` call so tests can inject failures by
/// value name via [`INJECTED_SET_VALUE_FAILURE`].
fn write_reg_value<T: winreg::types::ToRegValue>(
    key: &RegKey,
    name: &str,
    value: &T,
) -> io::Result<()> {
    if injected_set_value_failure(name) {
        return Err(io::Error::other("injected set_value failure"));
    }
    key.set_value(name, value)
}

/// Test hook: when `Some(name)`, [`write_reg_value`] fails for that registry
/// value name — lets tests cover `set_value` error paths deterministically.
/// Always compiled (not `cfg(test)`-gated) so both build profiles emit
/// identical code; outside tests it simply stays `None`.
static INJECTED_SET_VALUE_FAILURE: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

/// Locks [`INJECTED_SET_VALUE_FAILURE`], recovering the guard even when the
/// mutex was poisoned by a panicking test. Shared by the reader and the
/// test-only setter so the lock logic exists exactly once.
fn injected_failure_slot() -> std::sync::MutexGuard<'static, Option<String>> {
    INJECTED_SET_VALUE_FAILURE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn injected_set_value_failure(name: &str) -> bool {
    injected_failure_slot().as_deref() == Some(name)
}

fn remove_current_user_entry() -> Result<(), String> {
    remove_current_user_entry_with(&mut || {
        RegKey::predef(HKEY_CURRENT_USER).delete_subkey_all(UNINSTALL_KEY)
    })
}

/// Testable core of [`remove_current_user_entry`]: the registry deletion is
/// injected so every match arm can be exercised without a real registry
/// failure. Takes `&mut dyn FnMut` (not a generic) so all callers share a
/// single monomorphized body — otherwise each closure type would emit its own
/// copy and leave per-instantiation regions uncovered.
fn remove_current_user_entry_with(
    delete: &mut dyn FnMut() -> io::Result<()>,
) -> Result<(), String> {
    log::trace!("remove_current_user_entry()");
    match delete() {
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
    let root = RegKey::predef(HKEY_LOCAL_MACHINE);
    remove_all_users_entries_with(&|flags| root.delete_subkey_with_flags(UNINSTALL_KEY, flags))
}

/// Testable core of [`remove_all_users_entries`]: deletions are injected so
/// every match arm can be exercised without real registry failures. Takes
/// `&dyn Fn` (not a generic) for the same single-instantiation reason as
/// [`remove_current_user_entry_with`].
fn remove_all_users_entries_with(delete: &dyn Fn(u32) -> io::Result<()>) -> Result<(), String> {
    log::trace!("remove_all_users_entries()");
    for flags in [KEY_WOW64_64KEY, KEY_WOW64_32KEY] {
        match delete(flags) {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::EnvGuard;

    /// Test-only setter for [`INJECTED_SET_VALUE_FAILURE`].
    fn inject_set_value_failure(name: Option<&str>) {
        *injected_failure_slot() = name.map(ToString::to_string);
    }

    fn io_error(kind: ErrorKind) -> io::Error {
        io::Error::new(kind, "test error")
    }

    #[test]
    fn create_key_error_formats_message() {
        let error = create_key_error(io_error(ErrorKind::PermissionDenied));
        assert!(error.contains("Failed to create uninstall registry key"));
    }

    #[test]
    fn set_value_error_formats_message_with_value_name() {
        let error = set_value_error("DisplayName", io_error(ErrorKind::PermissionDenied));
        assert_eq!(error, "Failed to set DisplayName: test error");
    }

    #[test]
    fn write_uninstall_entry_writes_current_user_entry() {
        let _guard = EnvGuard::new();
        let _ = remove_uninstall_entry(InstallScope::CurrentUser);

        let dir = tempfile::tempdir().unwrap();
        write_uninstall_entry(dir.path(), "1.2.3", "Tester", InstallScope::CurrentUser).unwrap();

        let key = RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey(UNINSTALL_KEY)
            .unwrap();
        assert_eq!(
            key.get_value::<String, _>("DisplayName").unwrap(),
            "Android UI MCP Server"
        );
        assert_eq!(
            key.get_value::<String, _>("DisplayVersion").unwrap(),
            "1.2.3"
        );
        assert_eq!(key.get_value::<String, _>("Publisher").unwrap(), "Tester");
        assert_eq!(
            key.get_value::<String, _>("InstallLocation").unwrap(),
            dir.path().display().to_string()
        );
        assert_eq!(
            key.get_value::<String, _>("InstallScope").unwrap(),
            "current-user"
        );
        assert_eq!(
            key.get_value::<String, _>("UninstallString").unwrap(),
            format!(
                "\"{}\" --uninstall --scope current-user",
                dir.path()
                    .join("Uninstall Android UI MCP Server.exe")
                    .display()
            )
        );
        assert_eq!(key.get_value::<u32, _>("NoModify").unwrap(), 1);
        assert_eq!(key.get_value::<u32, _>("NoRepair").unwrap(), 1);

        let _ = remove_uninstall_entry(InstallScope::CurrentUser);
    }

    #[test]
    fn write_uninstall_entry_fails_when_string_value_cannot_be_set() {
        let _guard = EnvGuard::new();
        let _ = remove_uninstall_entry(InstallScope::CurrentUser);
        inject_set_value_failure(Some("DisplayName"));

        let dir = tempfile::tempdir().unwrap();
        let result =
            write_uninstall_entry(dir.path(), "1.0.0", "Tester", InstallScope::CurrentUser);
        inject_set_value_failure(None);

        assert!(result.unwrap_err().contains("Failed to set DisplayName"));
        let _ = remove_uninstall_entry(InstallScope::CurrentUser);
    }

    #[test]
    fn write_uninstall_entry_fails_when_u32_value_cannot_be_set() {
        let _guard = EnvGuard::new();
        let _ = remove_uninstall_entry(InstallScope::CurrentUser);
        inject_set_value_failure(Some("NoModify"));

        let dir = tempfile::tempdir().unwrap();
        let result =
            write_uninstall_entry(dir.path(), "1.0.0", "Tester", InstallScope::CurrentUser);
        inject_set_value_failure(None);

        assert!(result.unwrap_err().contains("Failed to set NoModify"));
        let _ = remove_uninstall_entry(InstallScope::CurrentUser);
    }

    #[test]
    fn write_uninstall_entry_all_users_fails_without_admin() {
        // The elevation override only fakes the *report*; HKLM writes still
        // require a genuinely non-elevated token, so the real operations stay
        // gated on the real check. Running both override modes covers the
        // guard's skip path on any host.
        let _guard = EnvGuard::new();
        for elevated in [false, true] {
            let _elevated = crate::privilege::ElevatedOverrideGuard::new(elevated);
            if !crate::privilege::is_elevated() && !crate::privilege::is_elevated_real() {
                let _ = remove_uninstall_entry(InstallScope::AllUsers);

                let dir = tempfile::tempdir().unwrap();
                let result =
                    write_uninstall_entry(dir.path(), "1.0.0", "Tester", InstallScope::AllUsers);
                // Best-effort cleanup in case the write unexpectedly succeeded.
                let _ = remove_uninstall_entry(InstallScope::AllUsers);
                assert!(result.is_err());
            }
        }
    }

    #[test]
    fn remove_uninstall_entry_current_user_tolerates_missing_entry() {
        let _guard = EnvGuard::new();
        let _ = remove_uninstall_entry(InstallScope::CurrentUser);
        assert!(remove_uninstall_entry(InstallScope::CurrentUser).is_ok());
    }

    #[test]
    fn remove_uninstall_entry_current_user_removes_existing_entry() {
        let _guard = EnvGuard::new();
        let _ = remove_uninstall_entry(InstallScope::CurrentUser);

        let dir = tempfile::tempdir().unwrap();
        write_uninstall_entry(dir.path(), "1.0.0", "Tester", InstallScope::CurrentUser).unwrap();
        assert!(remove_uninstall_entry(InstallScope::CurrentUser).is_ok());
        assert!(
            RegKey::predef(HKEY_CURRENT_USER)
                .open_subkey(UNINSTALL_KEY)
                .is_err()
        );
    }

    #[test]
    fn remove_uninstall_entry_all_users_fails_without_admin() {
        // Elevated runners could delete the machine's real HKLM uninstall
        // entry — skip the call there entirely. Both override modes run so
        // the guard's skip path is covered on any host.
        let _guard = EnvGuard::new();
        for elevated in [false, true] {
            let _elevated = crate::privilege::ElevatedOverrideGuard::new(elevated);
            if !crate::privilege::is_elevated() && !crate::privilege::is_elevated_real() {
                assert!(remove_uninstall_entry(InstallScope::AllUsers).is_err());
            }
        }
    }

    #[test]
    fn remove_current_user_entry_with_handles_all_outcomes() {
        assert!(remove_current_user_entry_with(&mut || Ok(())).is_ok());
        assert!(remove_current_user_entry_with(&mut || Err(io_error(ErrorKind::NotFound))).is_ok());
        let error =
            remove_current_user_entry_with(&mut || Err(io_error(ErrorKind::PermissionDenied)))
                .unwrap_err();
        assert!(error.contains("current-user uninstall entry"));
    }

    #[test]
    fn remove_all_users_entries_with_handles_all_outcomes() {
        assert!(remove_all_users_entries_with(&|_| Ok(())).is_ok());
        assert!(remove_all_users_entries_with(&|_| Err(io_error(ErrorKind::NotFound))).is_ok());
        let error = remove_all_users_entries_with(&|_| Err(io_error(ErrorKind::PermissionDenied)))
            .unwrap_err();
        assert!(error.contains("all-users uninstall entry"));
    }
}
