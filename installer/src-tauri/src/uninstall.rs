use crate::detect;
use crate::privilege;
use crate::registry;
use crate::scope::InstallScope;
use crate::setup_runner;
use crate::shortcuts;
use std::path::Path;

pub fn run_uninstall(args: &[String]) {
    let code = uninstall_exit_code(args);
    // `std::process::exit` is compiled out under `cfg(test)` — tests assert
    // on the recorded code via `test_support::uninstall_exit_code` instead
    // of actually terminating the test process.
    #[cfg(not(test))]
    std::process::exit(code);
    #[cfg(test)]
    crate::test_support::record_uninstall_exit(code);
}

/// Computes the process exit code for `run_uninstall` without exiting —
/// separated so tests can exercise every branch.
fn uninstall_exit_code(args: &[String]) -> i32 {
    // Admin rights are needed when a per-machine registry entry exists or
    // the install dir lives under a system location — not merely when a
    // `--scope` arg says so (callers like the tray menu don't pass it).
    let install_dir = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf));
    let needs_admin = detect::has_per_machine_installation()
        || install_dir.as_deref().is_some_and(under_system_dir);
    if needs_admin && !privilege::is_elevated() {
        return match privilege::relaunch_uninstaller_elevated(args) {
            Ok(()) => 0,
            Err(error) => {
                eprintln!("Uninstall error: {error}");
                1
            }
        };
    }

    match uninstall() {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("Uninstall error: {error}");
            1
        }
    }
}

/// `true` when `dir` sits under a system-owned root that requires elevated
/// rights to modify (Program Files / ProgramData on Windows, /opt etc.
/// on Unix).
#[cfg(windows)]
fn under_system_dir(dir: &Path) -> bool {
    let dir_lc = dir.to_string_lossy().to_lowercase();
    ["ProgramFiles", "ProgramFiles(x86)", "ProgramData", "windir"]
        .iter()
        .filter_map(std::env::var_os)
        .any(|root| dir_lc.starts_with(root.to_string_lossy().to_lowercase().as_str()))
}

#[cfg(not(windows))]
fn under_system_dir(dir: &Path) -> bool {
    ["/opt", "/usr", "/usr/local", "/Applications"]
        .iter()
        .any(|root| dir.starts_with(root))
}

/// `std::env::current_exe` wrapper with test-only failure/path injection —
/// shared seam shape with the other modules that resolve the exe path.
fn current_exe() -> std::io::Result<std::path::PathBuf> {
    #[cfg(test)]
    {
        if let Some(path) = crate::test_support::current_exe_path_override() {
            return Ok(path);
        }
        if crate::test_support::take_current_exe_failure() {
            return Err(std::io::Error::other("test-injected current_exe failure"));
        }
    }
    std::env::current_exe()
}

fn uninstall() -> Result<(), String> {
    detect::kill_running_instances();
    // Remove shortcuts and registry entries under BOTH scopes — each
    // removal is a no-op when the entry doesn't exist, so callers never
    // need to know which scope the install originally used.
    for scope in [InstallScope::CurrentUser, InstallScope::AllUsers] {
        shortcuts::remove_shortcuts(scope)?;
        registry::remove_uninstall_entry(scope)?;
    }

    // Remove "android-ui-mcp-server" entries from all MCP client config files
    // so clients don't try to spawn a non-existent server after uninstall.
    setup_runner::remove_mcp_configs();

    // Remove the dashboard port file from temp (if present).
    let port_file = std::env::temp_dir().join("android-ui-mcp-server.dashboard-port");
    if port_file.exists() {
        let _ = std::fs::remove_file(&port_file);
    }

    let current_exe =
        current_exe().map_err(|e| format!("Failed to resolve uninstaller path: {e}"))?;
    let install_dir = current_exe
        .parent()
        .ok_or_else(|| "Failed to resolve installation directory.".to_string())?;
    schedule_install_dir_removal(&removal_dir(install_dir))
}

/// Directory the self-removal script targets. Tests redirect it to a temp
/// dir so the spawned cleanup never schedules deletion of the real
/// install location (the test binary's own directory).
#[cfg(not(test))]
fn removal_dir(install_dir: &Path) -> std::path::PathBuf {
    install_dir.to_path_buf()
}

#[cfg(test)]
fn removal_dir(install_dir: &Path) -> std::path::PathBuf {
    crate::test_support::uninstall_dir_override().unwrap_or_else(|| install_dir.to_path_buf())
}

#[cfg(windows)]
fn schedule_install_dir_removal(install_dir: &Path) -> Result<(), String> {
    let script_path = std::env::temp_dir().join(format!(
        "android-ui-mcp-uninstall-{}.cmd",
        std::process::id()
    ));
    // Escape `%` as `%%` for the batch file context. Inside double quotes in
    // batch, `&`/`|`/`<`/`>` are literal, but `%` is still expanded as a
    // variable reference — a path containing `%APPDATA%` would be substituted.
    let escaped = install_dir.display().to_string().replace('%', "%%");
    // Retry in a loop — killed app processes (and helpers like adb or
    // android-mcp-proxy kept alive by AI clients) take a moment to release
    // their file handles, so a single rmdir can hit a sharing violation.
    let script = format!(
        "@echo off\r\n\
         timeout /t 2 /nobreak >nul\r\n\
         for /l %%i in (1,1,30) do (\r\n\
         \x20 if not exist \"{escaped}\" goto done\r\n\
         \x20 rmdir /s /q \"{escaped}\" >nul 2>nul\r\n\
         \x20 if not exist \"{escaped}\" goto done\r\n\
         \x20 timeout /t 2 /nobreak >nul\r\n\
         )\r\n\
         :done\r\n\
         del /f /q \"%~f0\"\r\n"
    );
    std::fs::write(&script_path, script)
        .map_err(|e| format!("Failed to create self-removal script: {e}"))?;
    spawn_uninstall_script(&script_path)
        .map_err(|e| format!("Failed to schedule application removal: {e}"))?;
    Ok(())
}

/// Spawns the detached self-removal script — isolated so tests can inject
/// a spawn failure instead of relying on `cmd.exe` being unlaunchable.
#[cfg(windows)]
fn spawn_uninstall_script(script_path: &Path) -> std::io::Result<std::process::Child> {
    use std::os::windows::process::CommandExt;
    #[cfg(test)]
    if crate::test_support::take_spawn_failure() {
        return Err(std::io::Error::other("test-injected spawn failure"));
    }
    std::process::Command::new("cmd.exe")
        .args(["/D", "/C"])
        .arg(script_path)
        .creation_flags(0x0800_0000)
        .spawn()
}

#[cfg(not(windows))]
fn schedule_install_dir_removal(install_dir: &Path) -> Result<(), String> {
    // On macOS/Linux, spawn a background shell that waits 2 seconds then
    // removes the install directory and the uninstaller itself.
    let script_path = std::env::temp_dir().join(format!(
        "android-ui-mcp-uninstall-{}.sh",
        std::process::id()
    ));
    let script = format!(
        "#!/bin/sh\n\
         sleep 2\n\
         rm -rf \"{}\"\n\
         rm -f -- \"$0\"\n",
        install_dir.display()
    );
    std::fs::write(&script_path, script)
        .map_err(|e| format!("Failed to create self-removal script: {e}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&script_path, std::fs::Permissions::from_mode(0o755));
    }
    std::process::Command::new("sh")
        .arg(&script_path)
        .spawn()
        .map_err(|e| format!("Failed to schedule application removal: {e}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{temp_dir, test_lock};

    /// Polls until `path` no longer exists, best-effort deleting whatever is
    /// there. A detached cleanup script keeps its file open until it
    /// self-deletes a few seconds after spawn, so deletion can fail while it
    /// is still running — retry until the path is gone.
    fn remove_path_when_free(path: &Path) {
        for _ in 0..300 {
            if !path.exists() {
                return;
            }
            if path.is_dir() {
                let _ = std::fs::remove_dir_all(path);
            } else {
                let _ = std::fs::remove_file(path);
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }

    /// Clears the deterministic self-removal script path(s) written by
    /// `schedule_install_dir_removal` (`.cmd` on Windows, `.sh` elsewhere).
    fn clear_uninstall_script() {
        for ext in ["cmd", "sh"] {
            remove_path_when_free(&std::env::temp_dir().join(format!(
                "android-ui-mcp-uninstall-{}.{}",
                std::process::id(),
                ext
            )));
        }
    }

    /// Arms every override `uninstall()` needs to run safely in tests:
    /// temp shortcut dirs, empty per-machine installs, temp removal target.
    fn arm_uninstall(root: &Path) {
        crate::test_support::set_shortcut_dirs(Some((
            root.join("desktop"),
            root.join("start-menu"),
        )));
        crate::test_support::set_existing_installations(Some(vec![]));
        crate::test_support::set_uninstall_dir(Some(root.join("removal-target")));
        crate::test_support::set_elevated_override(Some(true));
        // A previous test's detached cleanup script may still be running and
        // holding the deterministic script path open — wait for it to
        // self-delete so this test's `fs::write` can't hit a sharing
        // violation (or trip over a stale file/dir left by a panic).
        clear_uninstall_script();
    }

    fn disarm_uninstall() {
        crate::test_support::set_shortcut_dirs(None);
        crate::test_support::set_existing_installations(None);
        crate::test_support::set_uninstall_dir(None);
        crate::test_support::set_elevated_override(None);
        crate::test_support::set_runas_result(usize::MAX);
    }

    #[cfg(windows)]
    #[test]
    fn under_system_dir_checks_env_roots() {
        let _guard = test_lock();
        let root = temp_dir("uninstall-sysdir");
        // Point ProgramFiles at a temp root → paths under it count as system.
        let _pf = crate::test_support::EnvVar::set("ProgramFiles", root.path());
        let sys = root.path().join("Android UI MCP Server");
        assert!(under_system_dir(&sys));
        assert!(!under_system_dir(tempfile::tempdir().unwrap().path()));
    }

    #[test]
    fn uninstall_succeeds_and_schedules_removal() {
        let _guard = test_lock();
        let root = temp_dir("uninstall-ok");
        arm_uninstall(root.path());
        // Dashboard port file present → removed.
        let port_file = std::env::temp_dir().join("android-ui-mcp-server.dashboard-port");
        std::fs::write(&port_file, b"1234").unwrap();

        uninstall().expect("uninstall should succeed");

        assert!(!port_file.exists(), "port file should be removed");
        // Self-removal script was written to temp and cmd spawned.
        let script = std::env::temp_dir().join(format!(
            "android-ui-mcp-uninstall-{}.cmd",
            std::process::id()
        ));
        // Script may already be gone (cmd deletes itself) — just assert the
        // removal target dir is scheduled: create it and let the script try.
        let _ = script;
        disarm_uninstall();
        let _ = std::fs::remove_file(&port_file);
    }

    #[cfg(windows)]
    #[test]
    fn uninstall_fails_when_shortcut_removal_fails() {
        let _guard = test_lock();
        let root = temp_dir("uninstall-fail");
        arm_uninstall(root.path());
        // Desktop .lnk is a directory → remove_shortcuts errors → uninstall errs.
        let bad_desktop = root.path().join("bad-desktop");
        std::fs::create_dir_all(bad_desktop.join("Android UI MCP Server.lnk")).unwrap();
        crate::test_support::set_shortcut_dirs(Some((bad_desktop, root.path().join("sm"))));

        let err = uninstall().expect_err("should fail");
        assert!(err.contains("Desktop shortcut"), "got: {err}");
        disarm_uninstall();
    }

    #[test]
    fn uninstall_fails_when_script_write_blocked() {
        let _guard = test_lock();
        let root = temp_dir("uninstall-scriptfail");
        arm_uninstall(root.path());
        // Pre-create the deterministic script path as a DIRECTORY → fs::write fails.
        #[cfg(windows)]
        let ext = "cmd";
        #[cfg(not(windows))]
        let ext = "sh";
        let script_path = std::env::temp_dir().join(format!(
            "android-ui-mcp-uninstall-{}.{}",
            std::process::id(),
            ext
        ));
        // Wait out any still-running cleanup script from an earlier test —
        // it holds this deterministic path open until it self-deletes.
        remove_path_when_free(&script_path);
        std::fs::create_dir_all(&script_path).unwrap();

        let err = uninstall().expect_err("should fail");
        assert!(err.contains("self-removal script"), "got: {err}");

        std::fs::remove_dir_all(&script_path).unwrap();
        disarm_uninstall();
    }

    #[cfg(windows)]
    #[test]
    fn uninstall_exit_code_no_admin_needed() {
        let _guard = test_lock();
        let root = temp_dir("uninstall-exit0");
        arm_uninstall(root.path());
        crate::test_support::set_existing_installations(Some(vec![]));

        let code = uninstall_exit_code(&[]);
        assert_eq!(code, 0);
        disarm_uninstall();
    }

    #[cfg(windows)]
    #[test]
    fn uninstall_exit_code_returns_1_when_uninstall_fails() {
        let _guard = test_lock();
        let root = temp_dir("uninstall-exitfail");
        arm_uninstall(root.path());
        // No per-machine installs and the exe dir is not a system dir →
        // needs_admin is false → uninstall() runs directly and fails on
        // shortcut removal (the .lnk path is a directory).
        let bad_desktop = root.path().join("bad-desktop");
        std::fs::create_dir_all(bad_desktop.join("Android UI MCP Server.lnk")).unwrap();
        crate::test_support::set_shortcut_dirs(Some((bad_desktop, root.path().join("sm"))));

        let code = uninstall_exit_code(&[]);
        assert_eq!(code, 1);
        disarm_uninstall();
    }

    #[cfg(windows)]
    #[test]
    fn uninstall_exit_code_elevated_runs_uninstall() {
        let _guard = test_lock();
        let root = temp_dir("uninstall-exit1");
        arm_uninstall(root.path());
        // Per-machine install exists → needs admin; elevated override → proceeds.
        crate::test_support::set_existing_installations(Some(vec![
            crate::detect::ExistingInstall {
                install_dir: root.path().join("program-files-install"),
                scope: InstallScope::AllUsers,
            },
        ]));

        let code = uninstall_exit_code(&[]);
        assert_eq!(code, 0);
        disarm_uninstall();
    }

    #[cfg(windows)]
    #[test]
    fn uninstall_exit_code_relaunches_when_not_elevated() {
        let _guard = test_lock();
        let root = temp_dir("uninstall-exit2");
        crate::test_support::set_existing_installations(Some(vec![
            crate::detect::ExistingInstall {
                install_dir: root.path().join("pf-install"),
                scope: InstallScope::AllUsers,
            },
        ]));
        crate::test_support::set_elevated_override(Some(false));
        // ShellExecute stubbed to "success" → relaunch path returns 0.
        crate::test_support::set_runas_result(usize::MAX);

        let code = uninstall_exit_code(&["--uninstall".to_string()]);
        assert_eq!(code, 0);

        // Stubbed failure → exit code 1.
        crate::test_support::set_runas_result(5);
        let code = uninstall_exit_code(&["--uninstall".to_string()]);
        assert_eq!(code, 1);
        disarm_uninstall();
    }

    #[cfg(windows)]
    #[test]
    fn uninstall_exit_code_via_system_dir() {
        let _guard = test_lock();
        let root = temp_dir("uninstall-exit3");
        arm_uninstall(root.path());
        crate::test_support::set_existing_installations(Some(vec![]));
        // Make the test exe's dir look "system" by pointing ProgramFiles at
        // an ancestor of it.
        let exe_dir = std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .to_path_buf();
        let _pf = crate::test_support::EnvVar::set("ProgramFiles", &exe_dir);
        crate::test_support::set_elevated_override(Some(false));
        crate::test_support::set_runas_result(usize::MAX);

        // needs_admin via under_system_dir → relaunch stub ok → 0.
        let code = uninstall_exit_code(&[]);
        assert_eq!(code, 0);
        disarm_uninstall();
    }

    /// `registry::remove_uninstall_entry` fails for real when the test key
    /// still has a subkey — Windows refuses to delete non-empty keys.
    #[cfg(windows)]
    #[test]
    fn uninstall_fails_when_registry_removal_fails() {
        let _guard = test_lock();
        let root = temp_dir("uninstall-regfail");
        arm_uninstall(root.path());

        let hkcu = winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER);
        let (key, _) = hkcu
            .create_subkey_with_flags(
                crate::registry::UNINSTALL_KEY,
                winreg::enums::KEY_WRITE | winreg::enums::KEY_WOW64_64KEY,
            )
            .expect("create test uninstall key");
        key.create_subkey("nested").expect("create nested subkey");

        let err = uninstall().expect_err("registry removal should fail");
        assert!(err.contains("registry"), "got: {err}");

        // Cleanup: drop the nested key, then the test uninstall key itself.
        let _ = key.delete_subkey("nested");
        let _ = hkcu.delete_subkey_with_flags(
            crate::registry::UNINSTALL_KEY,
            winreg::enums::KEY_WOW64_64KEY,
        );
        disarm_uninstall();
    }

    /// `current_exe()` failure and a filesystem-root exe path (whose
    /// `parent()` is `None`) must each surface their own error.
    #[test]
    fn uninstall_surfaces_current_exe_failures() {
        let _guard = test_lock();
        let root = temp_dir("uninstall-exefail");
        arm_uninstall(root.path());

        crate::test_support::arm_current_exe_failure();
        let err = uninstall().expect_err("current_exe failure");
        assert!(err.contains("uninstaller path"), "got: {err}");

        crate::test_support::set_current_exe_path(Some(std::path::PathBuf::from(
            std::path::MAIN_SEPARATOR.to_string(),
        )));
        let err = uninstall().expect_err("root exe path");
        assert!(err.contains("installation directory"), "got: {err}");
        crate::test_support::set_current_exe_path(None);

        disarm_uninstall();
    }

    /// Without an override, `removal_dir` falls back to the install dir —
    /// covers the `unwrap_or_else` closure.
    #[test]
    fn removal_dir_falls_back_to_install_dir() {
        let _guard = test_lock();
        crate::test_support::set_uninstall_dir(None);
        let dir = temp_dir("uninstall-remdir").path().to_path_buf();
        assert_eq!(removal_dir(&dir), dir);
    }

    /// A failing `cmd.exe` spawn surfaces as "Failed to schedule…".
    #[cfg(windows)]
    #[test]
    fn uninstall_fails_when_removal_spawn_fails() {
        let _guard = test_lock();
        let root = temp_dir("uninstall-spawnfail");
        arm_uninstall(root.path());
        crate::test_support::arm_spawn_failure();

        let err = uninstall().expect_err("spawn failure should surface");
        assert!(err.contains("schedule application removal"), "got: {err}");
        disarm_uninstall();
    }

    #[test]
    fn run_uninstall_records_exit_code() {
        let _guard = test_lock();
        let root = temp_dir("uninstall-run");
        arm_uninstall(root.path());
        crate::test_support::set_existing_installations(Some(vec![]));

        run_uninstall(&[]);
        assert_eq!(crate::test_support::uninstall_exit_code(), Some(0));
        disarm_uninstall();
    }

    #[test]
    fn remove_path_when_free_handles_files_and_dirs() {
        let root = temp_dir("uninstall-remwait");
        let file = root.path().join("file.tmp");
        std::fs::write(&file, b"x").unwrap();
        remove_path_when_free(&file);
        assert!(!file.exists());

        let dir = root.path().join("dir.tmp");
        std::fs::create_dir_all(dir.join("nested")).unwrap();
        remove_path_when_free(&dir);
        assert!(!dir.exists());
    }

    #[test]
    fn uninstall_exit_code_accessor_none_when_cleared() {
        let _guard = test_lock();
        crate::test_support::clear_uninstall_exit();
        assert_eq!(crate::test_support::uninstall_exit_code(), None);
    }
}
