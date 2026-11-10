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
    use winreg::enums::{HKEY_CURRENT_USER, KEY_WOW64_64KEY};
    use winreg::{HKEY, RegKey};
    // Only the non-test `root_for` maps AllUsers onto HKLM.
    #[cfg(not(test))]
    use winreg::enums::HKEY_LOCAL_MACHINE;

    #[cfg(not(test))]
    pub(crate) const UNINSTALL_KEY: &str =
        "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Android UI MCP Server";
    /// Tests must never touch the real uninstall entry — they use a
    /// dedicated subkey under HKCU that is removed after each test.
    #[cfg(test)]
    pub(crate) const UNINSTALL_KEY: &str =
        "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Android UI MCP Server Tests";

    /// Maps an install scope to the registry root. Under `cfg(test)` the
    /// AllUsers arm also resolves to HKCU so tests can exercise both
    /// branches without ever writing to HKLM.
    #[cfg(not(test))]
    const fn root_for(scope: InstallScope) -> (HKEY, u32) {
        match scope {
            InstallScope::CurrentUser => (HKEY_CURRENT_USER, 0),
            InstallScope::AllUsers => (HKEY_LOCAL_MACHINE, KEY_WOW64_64KEY),
        }
    }

    #[cfg(test)]
    const fn root_for(scope: InstallScope) -> (HKEY, u32) {
        match scope {
            InstallScope::CurrentUser => (HKEY_CURRENT_USER, 0),
            InstallScope::AllUsers => (HKEY_CURRENT_USER, KEY_WOW64_64KEY),
        }
    }

    /// `RegKey::set_value` wrapper that lets tests inject per-value write
    /// failures — real HKCU writes virtually never fail, so this is the only
    /// way to exercise the `map_err` closures on the call sites.
    fn set_value<T: winreg::types::ToRegValue>(
        key: &RegKey,
        name: &str,
        value: &T,
    ) -> std::io::Result<()> {
        #[cfg(test)]
        if crate::test_support::registry_set_value_should_fail(name) {
            return Err(std::io::Error::other(
                "test-injected registry write failure",
            ));
        }
        key.set_value(name, value)
    }

    /// `RegKey::create_subkey_with_flags` wrapper with the same test-only
    /// failure injection as [`set_value`].
    fn create_uninstall_key(
        root: &RegKey,
        flags: u32,
    ) -> std::io::Result<(RegKey, winreg::enums::RegDisposition)> {
        #[cfg(test)]
        if crate::test_support::take_registry_create_subkey_fail() {
            return Err(std::io::Error::other(
                "test-injected registry create failure",
            ));
        }
        root.create_subkey_with_flags(UNINSTALL_KEY, flags | winreg::enums::KEY_WRITE)
    }

    pub(crate) fn write_uninstall_entry(
        install_dir: &Path,
        version: &str,
        publisher: &str,
        scope: InstallScope,
    ) -> Result<(), String> {
        #[cfg(test)]
        if crate::test_support::registry_write_should_fail() {
            return Err("test-injected registry write failure".to_string());
        }
        let (root, flags) = root_for(scope);
        let root = RegKey::predef(root);
        let (key, _) = create_uninstall_key(&root, flags)
            .map_err(|e| format!("Failed to create uninstall registry key: {e}"))?;

        let uninstaller = install_dir.join("Uninstall Android UI MCP Server.exe");
        let display_icon = install_dir.join("Android UI MCP Server.exe");

        set_value(&key, "DisplayName", &"Android UI MCP Server")
            .map_err(|e| format!("Failed to set DisplayName: {e}"))?;
        set_value(&key, "DisplayVersion", &version)
            .map_err(|e| format!("Failed to set DisplayVersion: {e}"))?;
        set_value(&key, "Publisher", &publisher)
            .map_err(|e| format!("Failed to set Publisher: {e}"))?;
        set_value(
            &key,
            "InstallLocation",
            &install_dir.to_string_lossy().to_string(),
        )
        .map_err(|e| format!("Failed to set InstallLocation: {e}"))?;
        set_value(
            &key,
            "UninstallString",
            &format!(
                "\"{}\" --uninstall --scope {}",
                uninstaller.to_string_lossy(),
                scope.cli_value()
            ),
        )
        .map_err(|e| format!("Failed to set UninstallString: {e}"))?;
        set_value(
            &key,
            "DisplayIcon",
            &display_icon.to_string_lossy().to_string(),
        )
        .map_err(|e| format!("Failed to set DisplayIcon: {e}"))?;
        set_value(&key, "NoModify", &1u32).map_err(|e| format!("Failed to set NoModify: {e}"))?;
        set_value(&key, "NoRepair", &1u32).map_err(|e| format!("Failed to set NoRepair: {e}"))?;

        Ok(())
    }

    pub(crate) fn remove_uninstall_entry(scope: InstallScope) -> Result<(), String> {
        let (root, flags) = root_for(scope);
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

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use crate::scope::InstallScope;
    use crate::test_support::{temp_dir, test_lock};
    use winreg::RegKey;
    use winreg::enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WOW64_64KEY, KEY_WRITE};

    /// Opens the dedicated test uninstall key for assertions.
    fn open_test_key() -> RegKey {
        RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey_with_flags(UNINSTALL_KEY, KEY_READ | KEY_WOW64_64KEY)
            .expect("test uninstall key should exist")
    }

    /// Deletes the test uninstall key and any subkeys — test cleanup.
    fn cleanup_test_key() {
        let root = RegKey::predef(HKEY_CURRENT_USER);
        // Delete possible leftover subkeys first.
        if let Ok(key) = root.open_subkey_with_flags(UNINSTALL_KEY, KEY_READ | KEY_WOW64_64KEY)
            && let Ok(subkeys) = key.enum_keys().collect::<Result<Vec<_>, _>>()
        {
            for sub in subkeys {
                let _ = key.delete_subkey(&sub);
            }
        }
        let _ = root.delete_subkey_with_flags(UNINSTALL_KEY, KEY_WOW64_64KEY);
    }

    #[test]
    fn writes_and_removes_entry_for_current_user() {
        let _guard = test_lock();
        cleanup_test_key();
        let dir = temp_dir("registry-cu");

        write_uninstall_entry(
            dir.path(),
            "1.2.3",
            "Test Publisher",
            InstallScope::CurrentUser,
        )
        .expect("write should succeed");

        let key = open_test_key();
        assert_eq!(
            key.get_value::<String, _>("DisplayName").unwrap(),
            "Android UI MCP Server"
        );
        assert_eq!(
            key.get_value::<String, _>("DisplayVersion").unwrap(),
            "1.2.3"
        );
        assert_eq!(
            key.get_value::<String, _>("Publisher").unwrap(),
            "Test Publisher"
        );
        assert_eq!(
            key.get_value::<String, _>("InstallLocation").unwrap(),
            dir.path().to_string_lossy()
        );
        let uninstall = key.get_value::<String, _>("UninstallString").unwrap();
        assert!(uninstall.contains("--uninstall"));
        assert!(uninstall.contains("current-user"));
        assert!(uninstall.contains("Uninstall Android UI MCP Server.exe"));
        assert!(
            key.get_value::<String, _>("DisplayIcon")
                .unwrap()
                .contains(".exe")
        );
        assert_eq!(key.get_value::<u32, _>("NoModify").unwrap(), 1);
        assert_eq!(key.get_value::<u32, _>("NoRepair").unwrap(), 1);

        remove_uninstall_entry(InstallScope::CurrentUser).expect("remove should succeed");
        let root = RegKey::predef(HKEY_CURRENT_USER);
        assert!(
            root.open_subkey_with_flags(UNINSTALL_KEY, KEY_READ)
                .is_err()
        );
        cleanup_test_key();
    }

    #[test]
    fn all_users_scope_stays_in_hkcu_under_test() {
        let _guard = test_lock();
        cleanup_test_key();
        let dir = temp_dir("registry-au");

        // Under cfg(test) root_for maps AllUsers onto HKCU — the real
        // HKLM uninstall hive is never touched by tests.
        write_uninstall_entry(dir.path(), "3.0.0", "Pub", InstallScope::AllUsers)
            .expect("write should succeed");

        let key = open_test_key();
        let uninstall = key.get_value::<String, _>("UninstallString").unwrap();
        assert!(uninstall.contains("all-users"));

        remove_uninstall_entry(InstallScope::AllUsers).expect("remove should succeed");
        cleanup_test_key();
    }

    #[test]
    fn remove_missing_entry_is_ok() {
        let _guard = test_lock();
        cleanup_test_key();
        remove_uninstall_entry(InstallScope::CurrentUser).expect("missing key is not an error");
        remove_uninstall_entry(InstallScope::AllUsers).expect("missing key is not an error");
    }

    /// Every registry failure inside `write_uninstall_entry` must surface
    /// as its own error message — real HKCU writes never fail, so the
    /// per-value/per-create seams simulate them.
    #[test]
    fn write_uninstall_entry_surfaces_each_registry_failure() {
        let _guard = test_lock();
        cleanup_test_key();
        let dir = temp_dir("registry-write-fail");

        crate::test_support::arm_registry_create_subkey_fail();
        let err = write_uninstall_entry(dir.path(), "1.0.0", "Pub", InstallScope::CurrentUser)
            .expect_err("create_subkey failure should surface");
        assert!(
            err.contains("Failed to create uninstall registry key"),
            "unexpected error: {err}"
        );

        for (name, msg) in [
            ("DisplayName", "Failed to set DisplayName"),
            ("DisplayVersion", "Failed to set DisplayVersion"),
            ("Publisher", "Failed to set Publisher"),
            ("InstallLocation", "Failed to set InstallLocation"),
            ("UninstallString", "Failed to set UninstallString"),
            ("DisplayIcon", "Failed to set DisplayIcon"),
            ("NoModify", "Failed to set NoModify"),
            ("NoRepair", "Failed to set NoRepair"),
        ] {
            crate::test_support::arm_registry_set_value_fail(name);
            let err = write_uninstall_entry(dir.path(), "1.0.0", "Pub", InstallScope::CurrentUser)
                .expect_err("set_value failure should surface");
            assert!(err.contains(msg), "expected '{msg}', got '{err}'");
            crate::test_support::disarm_registry_set_value_fail();
        }

        // A clean write still succeeds once the injections are disarmed.
        write_uninstall_entry(dir.path(), "1.0.0", "Pub", InstallScope::CurrentUser)
            .expect("write should succeed after disarm");
        cleanup_test_key();
    }

    #[test]
    fn remove_fails_when_key_has_subkeys() {
        let _guard = test_lock();
        cleanup_test_key();
        let root = RegKey::predef(HKEY_CURRENT_USER);
        let (key, _) = root
            .create_subkey_with_flags(UNINSTALL_KEY, KEY_WRITE | KEY_WOW64_64KEY)
            .expect("create test key");
        key.create_subkey("nested").expect("create nested subkey");

        // Windows refuses to delete a key that still has subkeys.
        let result = remove_uninstall_entry(InstallScope::CurrentUser);
        assert!(result.is_err(), "expected error, got {result:?}");

        cleanup_test_key();
    }
}
