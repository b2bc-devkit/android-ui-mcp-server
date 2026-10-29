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
    use windows::Win32::UI::Shell::{IsUserAnAdmin, ShellExecuteW};
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    use windows::core::PCWSTR;

    pub(crate) fn is_elevated() -> bool {
        // SAFETY: `IsUserAnAdmin` is a standard WinAPI call with no preconditions.
        unsafe { IsUserAnAdmin().as_bool() }
    }

    pub(crate) fn write_resume_request(request: &InstallRequest) -> Result<PathBuf, String> {
        let timestamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| format!("Failed to create resume request timestamp: {e}"))?
            .as_millis();
        let path = std::env::temp_dir().join(format!(
            "android-ui-mcp-installer-resume-{}-{timestamp}.json",
            std::process::id()
        ));
        let json = serde_json::to_string(request)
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
        let exe =
            std::env::current_exe().map_err(|e| format!("Failed to resolve current exe: {e}"))?;
        let exe_str: Vec<u16> = exe
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let verb: Vec<u16> = "runas\0".encode_utf16().collect();
        let params = format!("--resume \"{}\"", resume_path.display());
        let params: Vec<u16> = params.encode_utf16().chain(std::iter::once(0)).collect();
        // SAFETY: `ShellExecuteW` is a standard WinAPI call; all string pointers
        // are valid null-terminated UTF-16 buffers owned by this function.
        let result = unsafe {
            ShellExecuteW(
                None,
                PCWSTR(verb.as_ptr()),
                PCWSTR(exe_str.as_ptr()),
                PCWSTR(params.as_ptr()),
                None,
                SW_SHOWNORMAL,
            )
        };
        if result.0.addr() <= 32 {
            return Err("Failed to relaunch installer with elevation.".to_string());
        }
        Ok(())
    }

    pub(crate) fn relaunch_uninstaller_elevated(args: &[String]) -> Result<(), String> {
        let exe =
            std::env::current_exe().map_err(|e| format!("Failed to resolve current exe: {e}"))?;
        let exe_str: Vec<u16> = exe
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let verb: Vec<u16> = "runas\0".encode_utf16().collect();
        let params = args.join(" ");
        let params: Vec<u16> = params.encode_utf16().chain(std::iter::once(0)).collect();
        // SAFETY: `ShellExecuteW` is a standard WinAPI call; all string pointers
        // are valid null-terminated UTF-16 buffers owned by this function.
        let result = unsafe {
            ShellExecuteW(
                None,
                PCWSTR(verb.as_ptr()),
                PCWSTR(exe_str.as_ptr()),
                PCWSTR(params.as_ptr()),
                None,
                SW_SHOWNORMAL,
            )
        };
        if result.0.addr() <= 32 {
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
