//! Privilege/elevation handling — cross-platform.
//!
//! On Windows, uses `IsUserAnAdmin` + `ShellExecuteW("runas")` for UAC.
//! On macOS/Linux, elevation is not required (the user runs the installer
//! with appropriate permissions manually, e.g. via `sudo` or by placing
//! the app in `/Applications`).

#[cfg(windows)]
mod windows_impl {
    use crate::install::InstallRequest;
    use std::os::windows::ffi::OsStrExt;
    use std::path::PathBuf;
    use windows::Win32::UI::Shell::IsUserAnAdmin;

    pub(crate) fn is_elevated() -> bool {
        #[cfg(test)]
        if let Some(elevated) = crate::test_support::elevated_override() {
            return elevated;
        }
        // SAFETY: `IsUserAnAdmin` is a standard WinAPI call with no preconditions.
        unsafe { IsUserAnAdmin().as_bool() }
    }

    /// ShellExecuteW("runas", ...) — isolated so tests can stub the result
    /// instead of triggering a real UAC prompt. Returns the HINSTANCE
    /// address; values <= 32 are ShellExecute error codes.
    #[cfg(not(test))]
    fn shell_execute_runas(verb: &[u16], exe: &[u16], params: &[u16]) -> usize {
        use windows::Win32::UI::Shell::ShellExecuteW;
        use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
        use windows::core::PCWSTR;
        // SAFETY: `ShellExecuteW` is a standard WinAPI call; all string
        // pointers are valid null-terminated UTF-16 buffers owned by the
        // caller for the duration of the call.
        let result = unsafe {
            ShellExecuteW(
                None,
                PCWSTR(verb.as_ptr()),
                PCWSTR(exe.as_ptr()),
                PCWSTR(params.as_ptr()),
                None,
                SW_SHOWNORMAL,
            )
        };
        result.0.addr()
    }

    /// Test build: returns the stubbed result — never prompts UAC.
    #[cfg(test)]
    fn shell_execute_runas(_verb: &[u16], _exe: &[u16], _params: &[u16]) -> usize {
        crate::test_support::runas_result()
    }

    /// `std::env::current_exe` wrapper with test-only failure injection —
    /// the running exe can never realistically be unresolvable, so this is
    /// the only way to exercise the `map_err` closures on the call sites.
    fn current_exe() -> std::io::Result<PathBuf> {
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

    /// Serializes the resume request — `serde_json::to_string` on a plain
    /// data struct cannot fail naturally, so tests inject a real
    /// `serde_json::Error` (harvested from an actual failed parse) to
    /// exercise the `map_err` closure on the call site.
    fn serialize_resume_request(request: &InstallRequest) -> Result<String, serde_json::Error> {
        #[cfg(test)]
        if crate::test_support::take_resume_serialize_failure() {
            return Err(serde_json::from_str::<serde_json::Value>("{").unwrap_err());
        }
        serde_json::to_string(request)
    }

    pub(crate) fn write_resume_request(request: &InstallRequest) -> Result<PathBuf, String> {
        #[cfg(test)]
        let epoch_delta = if crate::test_support::take_resume_timestamp_failure() {
            // A real SystemTimeError: the epoch minus a future timestamp.
            std::time::UNIX_EPOCH
                .duration_since(std::time::SystemTime::now() + std::time::Duration::from_secs(1))
        } else {
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
        };
        #[cfg(not(test))]
        let epoch_delta = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
        let timestamp = epoch_delta
            .map_err(|e| format!("Failed to create resume request timestamp: {e}"))?
            .as_millis();
        let path = std::env::temp_dir().join(format!(
            "android-ui-mcp-installer-resume-{}-{timestamp}.json",
            std::process::id()
        ));
        let json = serialize_resume_request(request)
            .map_err(|e| format!("Failed to serialize resume request: {e}"))?;
        std::fs::write(&path, json).map_err(|e| format!("Failed to write resume request: {e}"))?;
        Ok(path)
    }

    pub(crate) fn take_resume_request() -> Result<Option<InstallRequest>, String> {
        // Look for resume request files in the temp directory.
        let temp = std::env::temp_dir();
        let entries =
            std::fs::read_dir(&temp).map_err(|e| format!("Failed to read temp directory: {e}"))?;
        for entry in entries.flatten() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if name.starts_with("android-ui-mcp-installer-resume-") && name.ends_with(".json") {
                let path = entry.path();
                if let Ok(content) = std::fs::read_to_string(&path) {
                    let request: InstallRequest = serde_json::from_str(&content)
                        .map_err(|e| format!("Failed to parse resume request: {e}"))?;
                    let _ = std::fs::remove_file(&path);
                    return Ok(Some(request));
                }
            }
        }
        Ok(None)
    }

    pub(crate) fn relaunch_installer_elevated(request: &InstallRequest) -> Result<(), String> {
        let resume_path = write_resume_request(request)?;
        let exe = current_exe().map_err(|e| format!("Failed to resolve current exe: {e}"))?;
        let exe_str: Vec<u16> = exe
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let verb: Vec<u16> = "runas\0".encode_utf16().collect();
        let params = format!("--resume \"{}\"", resume_path.display());
        let params: Vec<u16> = params.encode_utf16().chain(std::iter::once(0)).collect();
        if shell_execute_runas(&verb, &exe_str, &params) <= 32 {
            return Err("Failed to relaunch installer with elevation.".to_string());
        }
        Ok(())
    }

    pub(crate) fn relaunch_uninstaller_elevated(args: &[String]) -> Result<(), String> {
        let exe = current_exe().map_err(|e| format!("Failed to resolve current exe: {e}"))?;
        let exe_str: Vec<u16> = exe
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let verb: Vec<u16> = "runas\0".encode_utf16().collect();
        let params = args.join(" ");
        let params: Vec<u16> = params.encode_utf16().chain(std::iter::once(0)).collect();
        if shell_execute_runas(&verb, &exe_str, &params) <= 32 {
            return Err("Failed to relaunch uninstaller with elevation.".to_string());
        }
        Ok(())
    }
}

#[cfg(not(windows))]
mod unix_impl {
    use crate::install::InstallRequest;

    /// On non-Windows platforms, always returns `true` — the user is
    /// expected to run the installer with appropriate permissions.
    #[allow(
        clippy::missing_const_for_fn,
        reason = "kept non-const for signature parity with the Windows implementation"
    )]
    pub(crate) fn is_elevated() -> bool {
        true
    }

    /// No-op: resume requests are not supported on non-Windows platforms.
    #[allow(
        clippy::unnecessary_wraps,
        clippy::missing_const_for_fn,
        reason = "no-op stub kept for signature parity with the Windows implementation"
    )]
    pub(crate) fn take_resume_request() -> Result<Option<InstallRequest>, String> {
        Ok(None)
    }

    /// No-op: elevation is not supported on non-Windows platforms.
    pub(crate) fn relaunch_installer_elevated(_request: &InstallRequest) -> Result<(), String> {
        Err("Elevation is not supported on this platform.".to_string())
    }

    /// No-op: elevation is not supported on non-Windows platforms.
    pub(crate) fn relaunch_uninstaller_elevated(_args: &[String]) -> Result<(), String> {
        Err("Elevation is not supported on this platform.".to_string())
    }
}

#[cfg(not(windows))]
pub(crate) use unix_impl::*;
#[cfg(windows)]
pub(crate) use windows_impl::*;

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use crate::install::InstallRequest;
    use crate::scope::InstallScope;
    use crate::test_support::{
        clean_resume_requests, set_elevated_override, set_runas_result, test_lock,
    };

    fn sample_request() -> InstallRequest {
        InstallRequest {
            path: "C:\\Temp\\Install".to_string(),
            mcp_client_ids: vec!["cursor".to_string()],
            launch_after: true,
            scope: InstallScope::CurrentUser,
        }
    }

    #[test]
    fn is_elevated_uses_override() {
        let _guard = test_lock();
        set_elevated_override(Some(true));
        assert!(is_elevated());
        set_elevated_override(Some(false));
        assert!(!is_elevated());
        set_elevated_override(None);
        // Real IsUserAnAdmin — just assert it returns without panicking.
        let _ = is_elevated();
    }

    #[test]
    fn resume_request_roundtrip() {
        let _guard = test_lock();
        clean_resume_requests();
        let request = sample_request();

        let path = write_resume_request(&request).expect("write should succeed");
        assert!(path.exists());
        let content = std::fs::read_to_string(&path).unwrap();
        let parsed: InstallRequest = serde_json::from_str(&content).unwrap();
        assert_eq!(parsed.path, request.path);
        assert_eq!(parsed.mcp_client_ids, request.mcp_client_ids);
        assert_eq!(parsed.launch_after, request.launch_after);
        assert_eq!(parsed.scope, request.scope);

        // take_resume_request finds, parses, and deletes the file.
        let taken = take_resume_request().expect("take should succeed");
        let taken = taken.expect("a resume request should be present");
        assert_eq!(taken.path, request.path);
        assert!(!path.exists(), "resume file should be consumed");
        clean_resume_requests();
    }

    #[test]
    fn take_resume_request_empty_when_none() {
        let _guard = test_lock();
        clean_resume_requests();
        assert!(take_resume_request().unwrap().is_none());
    }

    #[test]
    fn take_resume_request_skips_non_json_and_unreadable() {
        let _guard = test_lock();
        clean_resume_requests();
        let temp = std::env::temp_dir();
        let pid = std::process::id();
        // Non-.json resume-prefixed file → skipped by name filter.
        std::fs::write(
            temp.join(format!("android-ui-mcp-installer-resume-{pid}-notes.txt")),
            b"not json",
        )
        .unwrap();
        // A *directory* named like a resume file → read_to_string fails → skipped.
        std::fs::create_dir_all(
            temp.join(format!("android-ui-mcp-installer-resume-{pid}-dir.json")),
        )
        .unwrap();

        assert!(take_resume_request().unwrap().is_none());
        clean_resume_requests();
    }

    #[test]
    fn take_resume_request_errors_on_bad_json() {
        let _guard = test_lock();
        clean_resume_requests();
        let temp = std::env::temp_dir();
        std::fs::write(
            temp.join(format!(
                "android-ui-mcp-installer-resume-{}-bad.json",
                std::process::id()
            )),
            b"{ not valid json",
        )
        .unwrap();

        let err = take_resume_request().expect_err("bad json should fail");
        assert!(err.contains("Failed to parse resume request"), "got: {err}");
        clean_resume_requests();
    }

    #[test]
    fn relaunch_installer_elevated_succeeds_with_stubbed_runas() {
        let _guard = test_lock();
        clean_resume_requests();
        set_runas_result(usize::MAX); // ShellExecute "success" (> 32)
        relaunch_installer_elevated(&sample_request()).expect("should succeed");
        // A resume file was written for the elevated process to consume.
        assert!(std::env::temp_dir().read_dir().unwrap().flatten().any(|e| {
            e.file_name()
                .to_string_lossy()
                .starts_with("android-ui-mcp-installer-resume-")
        }));
        clean_resume_requests();
        set_runas_result(usize::MAX);
    }

    #[test]
    fn relaunch_installer_elevated_fails_on_shell_error() {
        let _guard = test_lock();
        clean_resume_requests();
        set_runas_result(5); // <= 32 → ShellExecute error code
        let err = relaunch_installer_elevated(&sample_request()).expect_err("should fail");
        assert!(err.contains("elevation"), "got: {err}");
        clean_resume_requests();
        set_runas_result(usize::MAX);
    }

    /// Every fallible step inside `write_resume_request` /
    /// `take_resume_request` / the relaunch wrappers must surface its own
    /// error — clock/serde/fs failures are simulated via seams and a bogus
    /// TEMP directory.
    #[test]
    fn resume_request_io_failures_surface() {
        let _guard = test_lock();
        clean_resume_requests();

        // Clock-before-epoch SystemTimeError.
        crate::test_support::arm_resume_timestamp_failure();
        let err = write_resume_request(&sample_request()).expect_err("timestamp failure");
        assert!(err.contains("timestamp"), "got: {err}");

        // Injected serde_json::Error.
        crate::test_support::arm_resume_serialize_failure();
        let err = write_resume_request(&sample_request()).expect_err("serialize failure");
        assert!(err.contains("serialize"), "got: {err}");

        // TEMP/TMP pointed at a regular file → temp_dir() is not a
        // directory → the resume-file write and read_dir fail for real.
        let blocker_dir = crate::test_support::temp_dir("priv-temp-block");
        let blocker = blocker_dir.path().join("blocker");
        std::fs::write(&blocker, b"x").unwrap();
        let _tmp = crate::test_support::EnvVar::set("TMP", &blocker);
        let _tmp2 = crate::test_support::EnvVar::set("TEMP", &blocker);

        let err = write_resume_request(&sample_request()).expect_err("write failure");
        assert!(err.contains("write resume request"), "got: {err}");
        let err = take_resume_request().expect_err("read_dir failure");
        assert!(err.contains("read temp directory"), "got: {err}");
        // relaunch_installer_elevated propagates the write failure via `?`.
        let err = relaunch_installer_elevated(&sample_request()).expect_err("relaunch failure");
        assert!(err.contains("write resume request"), "got: {err}");
    }

    #[test]
    fn relaunch_commands_surface_current_exe_failure() {
        let _guard = test_lock();
        clean_resume_requests();

        crate::test_support::arm_current_exe_failure();
        let err = relaunch_installer_elevated(&sample_request()).expect_err("exe failure");
        assert!(err.contains("current exe"), "got: {err}");
        // The resume file is written before the exe lookup fails.
        clean_resume_requests();

        crate::test_support::arm_current_exe_failure();
        let err =
            relaunch_uninstaller_elevated(&["--uninstall".to_string()]).expect_err("exe failure");
        assert!(err.contains("current exe"), "got: {err}");
    }

    /// A `current_exe` path override feeds the elevated-relaunch exe path.
    #[test]
    fn current_exe_path_override_is_used() {
        let _guard = test_lock();
        set_runas_result(usize::MAX);
        crate::test_support::set_current_exe_path(Some(std::path::PathBuf::from(
            "C:\\fake\\installer.exe",
        )));
        relaunch_uninstaller_elevated(&["--uninstall".to_string()])
            .expect("override path should be used");
        crate::test_support::set_current_exe_path(None);
        set_runas_result(usize::MAX);
    }

    #[test]
    fn relaunch_uninstaller_elevated_both_outcomes() {
        let _guard = test_lock();
        set_runas_result(usize::MAX);
        relaunch_uninstaller_elevated(&["--uninstall".to_string(), "--silent".to_string()])
            .expect("should succeed");

        set_runas_result(2);
        let err =
            relaunch_uninstaller_elevated(&["--uninstall".to_string()]).expect_err("should fail");
        assert!(err.contains("uninstaller"), "got: {err}");
        set_runas_result(usize::MAX);
    }
}
