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

    /// Test hook: when set, [`current_exe`] fails — used to cover the error
    /// path of `remove_install_dir` without a real failure. Always compiled
    /// (not `cfg(test)`-gated) so both build profiles emit identical code;
    /// outside tests it simply stays `false`.
    pub(crate) static FAIL_CURRENT_EXE: std::sync::atomic::AtomicBool =
        std::sync::atomic::AtomicBool::new(false);

    /// Test hook: when set, [`find_existing_installations`] returns this
    /// list instead of probing the registry and filesystem — used to make
    /// removal/detection tests deterministic regardless of what is really
    /// installed on the machine running the tests. Always compiled (not
    /// `cfg(test)`-gated) so both build profiles emit identical code here;
    /// outside tests it simply stays `None`.
    pub(crate) static FIND_OVERRIDE: std::sync::Mutex<Option<Vec<ExistingInstall>>> =
        std::sync::Mutex::new(None);

    /// `std::env::current_exe` wrapper; tests can force a failure via
    /// [`FAIL_CURRENT_EXE`].
    fn current_exe() -> std::io::Result<PathBuf> {
        if FAIL_CURRENT_EXE.load(std::sync::atomic::Ordering::Relaxed) {
            return Err(std::io::Error::other("injected test failure"));
        }
        std::env::current_exe()
    }

    /// Force-kills any running application processes.
    pub fn kill_running_instances() {
        log::trace!("kill_running_instances()");
        let _ = crate::process::silent_command("taskkill")
            .args(["/F", "/IM", "Android UI MCP Server.exe"])
            .output();
    }

    /// Locks [`FIND_OVERRIDE`], recovering the guard even when the mutex
    /// was poisoned by a panicking test. Shared by
    /// [`find_existing_installations`] and the test helpers so the
    /// lock/unlock logic exists exactly once (avoids identical-code
    /// folding between call sites).
    pub(crate) fn find_override_guard()
    -> std::sync::MutexGuard<'static, Option<Vec<ExistingInstall>>> {
        FIND_OVERRIDE
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Finds existing installations via uninstall-registry entries and well-known directories.
    pub fn find_existing_installations() -> Vec<ExistingInstall> {
        log::trace!("find_existing_installations()");
        // Clone out of the guard first so the `MutexGuard` temporary is
        // dropped before the `if let` body runs (avoids holding the lock).
        let overridden = find_override_guard().clone();
        if let Some(found) = overridden {
            return found;
        }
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
            let removed_dir = install.install_dir.display().to_string();
            messages.push(format!("  Removed: {removed_dir}"));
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

        let current_exe = current_exe().map_err(|e| {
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
#[cfg(windows)]
pub fn has_per_machine_installation() -> bool {
    log::trace!("has_per_machine_installation()");
    find_existing_installations()
        .iter()
        .any(|install| install.scope == InstallScope::AllUsers)
}

/// Returns `true` when an all-users (per-machine) installation exists.
///
/// Non-Windows `find_existing_installations` is a `const fn` returning an
/// empty vec, so the `.any` closure above could never execute — a
/// `#[cfg]`-split keeps the unreachable line out of coverage.
#[cfg(not(windows))]
pub fn has_per_machine_installation() -> bool {
    log::trace!("has_per_machine_installation()");
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(windows)]
    use crate::registry;
    #[cfg(windows)]
    use crate::testutil::EnvGuard;
    #[cfg(windows)]
    use std::path::Path;
    #[cfg(windows)]
    use winreg::RegKey;
    #[cfg(windows)]
    use winreg::enums::HKEY_CURRENT_USER;

    /// Redirect every environment variable consulted by install detection,
    /// shortcut handling, and scope resolution into `root` so tests never
    /// touch real user directories or the real installation.
    #[cfg(windows)]
    fn redirect_env(env: &mut EnvGuard, root: &Path) {
        env.set("LOCALAPPDATA", root.join("localappdata"));
        env.set("ProgramFiles", root.join("programfiles"));
        env.set("ProgramFiles(x86)", root.join("programfiles86"));
        env.set("USERPROFILE", root.join("userprofile"));
        env.set("APPDATA", root.join("appdata"));
        env.set("PUBLIC", root.join("public"));
        env.set("PROGRAMDATA", root.join("programdata"));
    }

    /// Remove any leftover HKCU uninstall entry so registry reads start
    /// from a clean slate.
    #[cfg(windows)]
    fn clean_uninstall_entry() {
        let _ = registry::remove_uninstall_entry(InstallScope::CurrentUser);
    }

    /// Lock [`super::imp::FIND_OVERRIDE`], recovering the guard even when the
    /// mutex was poisoned by a panicking test.
    #[cfg(windows)]
    fn find_override_slot() -> std::sync::MutexGuard<'static, Option<Vec<ExistingInstall>>> {
        super::imp::find_override_guard()
    }

    /// Install a fake [`ExistingInstall`] into the find override; the guard
    /// restores real detection on drop (even on panic).
    #[cfg(windows)]
    struct FindOverrideGuard;

    #[cfg(windows)]
    impl FindOverrideGuard {
        fn set(value: Option<Vec<ExistingInstall>>) -> Self {
            *find_override_slot() = value;
            Self
        }
    }

    #[cfg(windows)]
    impl Drop for FindOverrideGuard {
        fn drop(&mut self) {
            *find_override_slot() = None;
        }
    }

    /// Build an [`ExistingInstall`] pointing at `dir`.
    #[cfg(windows)]
    fn fake_install(dir: &Path, scope: InstallScope) -> ExistingInstall {
        ExistingInstall {
            install_dir: dir.to_path_buf(),
            scope,
        }
    }

    /// Write a minimal HKCU uninstall entry directly, bypassing
    /// `write_uninstall_entry`, so tests control which values exist.
    /// `install_location` of `None` omits the `InstallLocation` value.
    #[cfg(windows)]
    fn write_raw_uninstall_entry(install_location: Option<&str>) {
        let _ = RegKey::predef(HKEY_CURRENT_USER).delete_subkey_all(registry::UNINSTALL_KEY);
        let (key, _) = RegKey::predef(HKEY_CURRENT_USER)
            .create_subkey(registry::UNINSTALL_KEY)
            .unwrap();
        key.set_value("DisplayName", &"Raw Entry").unwrap();
        if let Some(location) = install_location {
            key.set_value("InstallLocation", &location).unwrap();
        }
    }

    #[cfg(windows)]
    #[test]
    fn kill_running_instances_runs_without_error() {
        kill_running_instances();
    }

    #[cfg(windows)]
    #[test]
    fn find_existing_installations_uses_fallback_dirs() {
        let mut env = EnvGuard::new();
        let root = tempfile::tempdir().unwrap();
        redirect_env(&mut env, root.path());
        // Exercise the `ProgramFiles(x86)`-unset fallback arm as well.
        env.remove("ProgramFiles(x86)");
        clean_uninstall_entry();

        // Only the CurrentUser fallback directory exists inside the sandbox.
        std::fs::create_dir_all(
            root.path()
                .join("localappdata")
                .join("Programs")
                .join("Android UI MCP Server"),
        )
        .unwrap();

        let installs = find_existing_installations();
        // The machine may have its own registry entries; only assert on the
        // entries that point into our sandbox.
        let ours: Vec<_> = installs
            .iter()
            .filter(|i| i.install_dir.starts_with(root.path()))
            .collect();
        assert_eq!(ours.len(), 1);
        assert_eq!(ours[0].scope, InstallScope::CurrentUser);
        assert!(ours[0].install_dir.ends_with("Android UI MCP Server"));
    }

    #[cfg(windows)]
    #[test]
    fn find_existing_installations_reads_registry_entry() {
        let mut env = EnvGuard::new();
        let root = tempfile::tempdir().unwrap();
        redirect_env(&mut env, root.path());
        clean_uninstall_entry();

        let install = tempfile::tempdir().unwrap();
        registry::write_uninstall_entry(
            install.path(),
            "1.0.0",
            "Tester",
            InstallScope::CurrentUser,
        )
        .unwrap();

        let installs = find_existing_installations();
        assert!(installs.iter().any(|i| {
            i.install_dir.as_path() == install.path() && i.scope == InstallScope::CurrentUser
        }));

        clean_uninstall_entry();
    }

    #[cfg(windows)]
    #[test]
    fn find_existing_installations_deduplicates_entries() {
        let mut env = EnvGuard::new();
        let root = tempfile::tempdir().unwrap();
        redirect_env(&mut env, root.path());
        clean_uninstall_entry();

        // The same directory reachable via the registry entry AND the
        // CurrentUser fallback dir must collapse to a single result.
        let shared = root
            .path()
            .join("localappdata")
            .join("Programs")
            .join("Android UI MCP Server");
        std::fs::create_dir_all(&shared).unwrap();
        registry::write_uninstall_entry(&shared, "1.0.0", "Tester", InstallScope::CurrentUser)
            .unwrap();

        let installs = find_existing_installations();
        assert_eq!(
            installs.iter().filter(|i| i.install_dir == shared).count(),
            1
        );

        clean_uninstall_entry();
    }

    #[cfg(windows)]
    #[test]
    fn find_existing_installations_skips_empty_install_location() {
        let mut env = EnvGuard::new();
        let root = tempfile::tempdir().unwrap();
        redirect_env(&mut env, root.path());
        clean_uninstall_entry();
        // `InstallLocation` present but empty → the entry is skipped.
        write_raw_uninstall_entry(Some(""));

        let installs = find_existing_installations();
        assert!(
            installs
                .iter()
                .all(|i| !i.install_dir.as_os_str().is_empty())
        );

        clean_uninstall_entry();
    }

    #[cfg(windows)]
    #[test]
    fn find_existing_installations_tolerates_missing_install_location() {
        let mut env = EnvGuard::new();
        let root = tempfile::tempdir().unwrap();
        redirect_env(&mut env, root.path());
        clean_uninstall_entry();
        // No `InstallLocation` value at all → the entry is skipped.
        write_raw_uninstall_entry(None);

        let installs = find_existing_installations();
        assert!(
            installs
                .iter()
                .all(|i| !i.install_dir.as_os_str().is_empty())
        );

        clean_uninstall_entry();
    }

    #[cfg(windows)]
    #[test]
    fn find_existing_installations_recovers_from_poisoned_override() {
        let _guard = EnvGuard::new();
        // Poison FIND_OVERRIDE by panicking while holding the lock.
        let poisoned = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _held = find_override_slot();
            panic!("intentional poison");
        }));
        assert!(poisoned.is_err());

        // The override machinery must recover the guard and keep working.
        let _find_override = FindOverrideGuard::set(Some(vec![fake_install(
            Path::new("C:\\mcp-common-poison-test"),
            InstallScope::CurrentUser,
        )]));
        assert_eq!(find_existing_installations().len(), 1);
    }

    #[cfg(windows)]
    #[test]
    fn remove_existing_installations_reports_when_none_found() {
        let _guard = EnvGuard::new();
        let _find_override = FindOverrideGuard::set(Some(Vec::new()));

        let messages = remove_existing_installations().unwrap();
        assert!(
            messages
                .iter()
                .any(|m| m.contains("No existing installations found"))
        );
    }

    #[cfg(windows)]
    #[test]
    fn remove_existing_installations_removes_files_and_entries() {
        let mut env = EnvGuard::new();
        let root = tempfile::tempdir().unwrap();
        redirect_env(&mut env, root.path());

        let install = tempfile::tempdir().unwrap();
        std::fs::write(install.path().join("app.exe"), b"bin").unwrap();
        registry::write_uninstall_entry(
            install.path(),
            "1.0.0",
            "Tester",
            InstallScope::CurrentUser,
        )
        .unwrap();
        let _find_override = FindOverrideGuard::set(Some(vec![fake_install(
            install.path(),
            InstallScope::CurrentUser,
        )]));

        let messages = remove_existing_installations().unwrap();

        assert!(messages.iter().any(|m| m.contains("Removed:")));
        assert!(
            messages
                .iter()
                .any(|m| m.contains("Existing installation data removed."))
        );
        assert!(!install.path().exists());
        // The uninstall entry was removed too.
        assert!(
            RegKey::predef(HKEY_CURRENT_USER)
                .open_subkey(registry::UNINSTALL_KEY)
                .is_err()
        );
    }

    #[cfg(windows)]
    #[test]
    fn remove_existing_installations_tolerates_missing_install_dir() {
        let mut env = EnvGuard::new();
        let root = tempfile::tempdir().unwrap();
        redirect_env(&mut env, root.path());

        // Registry entries are reported even when the directory is gone.
        let ghost = root.path().join("does-not-exist");
        let _find_override =
            FindOverrideGuard::set(Some(vec![fake_install(&ghost, InstallScope::CurrentUser)]));

        let messages = remove_existing_installations().unwrap();
        assert!(messages.iter().any(|m| m.contains("Removed:")));
    }

    #[cfg(windows)]
    #[test]
    fn remove_existing_installations_fails_when_exe_runs_inside_install_dir() {
        let mut env = EnvGuard::new();
        let root = tempfile::tempdir().unwrap();
        redirect_env(&mut env, root.path());

        // The test binary lives under the repository root, so pointing the
        // install dir there triggers the "installer is running from that
        // directory" guard (the directory itself is never removed).
        let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .unwrap();
        let _find_override = FindOverrideGuard::set(Some(vec![fake_install(
            repo_root,
            InstallScope::CurrentUser,
        )]));

        let error = remove_existing_installations().unwrap_err();
        assert!(error.contains("Cannot remove"));
    }

    #[cfg(windows)]
    #[test]
    fn remove_existing_installations_fails_when_dir_cannot_be_removed() {
        let mut env = EnvGuard::new();
        let root = tempfile::tempdir().unwrap();
        redirect_env(&mut env, root.path());

        // InstallLocation pointing at a regular file: it "exists" but
        // remove_dir_all cannot delete it as a directory.
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("not-a-dir.txt");
        std::fs::write(&file, b"x").unwrap();
        let _find_override =
            FindOverrideGuard::set(Some(vec![fake_install(&file, InstallScope::CurrentUser)]));

        let error = remove_existing_installations().unwrap_err();
        assert!(error.contains("Failed to remove existing installation"));
    }

    #[cfg(windows)]
    #[test]
    fn remove_existing_installations_fails_when_shortcut_removal_fails() {
        let mut env = EnvGuard::new();
        let root = tempfile::tempdir().unwrap();
        redirect_env(&mut env, root.path());

        // A directory where the Desktop .lnk belongs makes remove_file fail
        // with a non-NotFound error once files and registry entries are gone.
        let blocker = root
            .path()
            .join("userprofile")
            .join("Desktop")
            .join("Android UI MCP Server.lnk");
        std::fs::create_dir_all(&blocker).unwrap();

        let install = tempfile::tempdir().unwrap();
        let _find_override = FindOverrideGuard::set(Some(vec![fake_install(
            install.path(),
            InstallScope::CurrentUser,
        )]));

        let error = remove_existing_installations().unwrap_err();
        assert!(error.contains("Failed to remove Desktop shortcut"));
    }

    #[cfg(windows)]
    #[test]
    fn remove_existing_installations_fails_when_current_exe_unresolvable() {
        let mut env = EnvGuard::new();
        let root = tempfile::tempdir().unwrap();
        redirect_env(&mut env, root.path());

        let install = tempfile::tempdir().unwrap();
        let _find_override = FindOverrideGuard::set(Some(vec![fake_install(
            install.path(),
            InstallScope::CurrentUser,
        )]));

        super::imp::FAIL_CURRENT_EXE.store(true, std::sync::atomic::Ordering::Relaxed);
        let result = remove_existing_installations();
        super::imp::FAIL_CURRENT_EXE.store(false, std::sync::atomic::Ordering::Relaxed);

        let error = result.unwrap_err();
        assert!(error.contains("Failed to resolve the running installer path"));
    }

    #[cfg(windows)]
    #[test]
    fn remove_existing_installations_fails_on_all_users_registry_removal() {
        let mut env = EnvGuard::new();
        let root = tempfile::tempdir().unwrap();
        redirect_env(&mut env, root.path());

        // The elevation override only fakes the *report*; HKLM removal still
        // requires a genuinely non-elevated token, so the real operations
        // stay gated on the real check. Running both override modes covers
        // the guard's skip path on any host.
        for elevated in [false, true] {
            let _elevated = crate::privilege::ElevatedOverrideGuard::new(elevated);
            if !crate::privilege::is_elevated() && !crate::privilege::is_elevated_real() {
                // An AllUsers install: the directory is removed fine, but
                // removing the HKLM uninstall entry requires elevation → error.
                let install = tempfile::tempdir().unwrap();
                let _find_override = FindOverrideGuard::set(Some(vec![fake_install(
                    install.path(),
                    InstallScope::AllUsers,
                )]));

                let result = remove_existing_installations();
                assert!(result.is_err());
                // The install dir was still removed before the registry failure.
                assert!(!install.path().exists());
            }
        }
    }

    #[cfg(windows)]
    #[test]
    fn has_per_machine_installation_detects_all_users() {
        let _guard = EnvGuard::new();
        let dir = tempfile::tempdir().unwrap();
        let _find_override =
            FindOverrideGuard::set(Some(vec![fake_install(dir.path(), InstallScope::AllUsers)]));

        assert!(has_per_machine_installation());
    }

    #[cfg(windows)]
    #[test]
    fn has_per_machine_installation_false_without_all_users() {
        let _guard = EnvGuard::new();
        let _find_override = FindOverrideGuard::set(Some(Vec::new()));

        assert!(!has_per_machine_installation());
    }

    #[cfg(not(windows))]
    #[test]
    fn kill_running_instances_is_noop() {
        kill_running_instances();
    }

    #[cfg(not(windows))]
    #[test]
    fn find_existing_installations_is_empty() {
        assert!(find_existing_installations().is_empty());
    }

    #[cfg(not(windows))]
    #[test]
    fn remove_existing_installations_reports_no_detection() {
        let messages = remove_existing_installations().unwrap();
        assert!(messages.iter().any(|m| m.contains("Non-Windows")));
    }

    #[cfg(not(windows))]
    #[test]
    fn has_per_machine_installation_is_false() {
        assert!(!has_per_machine_installation());
    }
}
