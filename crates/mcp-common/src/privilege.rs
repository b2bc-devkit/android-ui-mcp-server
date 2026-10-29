use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use windows::Win32::UI::Shell::{IsUserAnAdmin, ShellExecuteW};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::PCWSTR;

/// Returns `true` when the current process runs with administrator rights.
pub fn is_elevated() -> bool {
    // SAFETY: `IsUserAnAdmin` is a standard WinAPI call with no preconditions.
    unsafe { IsUserAnAdmin().as_bool() }
}

/// Relaunches `exe` with `parameters` elevated via the UAC "runas" verb.
///
/// # Errors
/// Returns an error when the elevation prompt was cancelled or the launch failed.
pub fn relaunch_elevated(exe: &Path, parameters: &str) -> Result<(), String> {
    shell_execute_runas(exe, parameters)
}

fn shell_execute_runas(executable: &Path, parameters: &str) -> Result<(), String> {
    let operation = wide("runas");
    let executable = wide(executable.as_os_str());
    let parameters = wide(parameters);
    // SAFETY: `ShellExecuteW` is a standard WinAPI call; all string pointers are
    // valid null-terminated UTF-16 buffers owned by this function.
    let result = unsafe {
        ShellExecuteW(
            None,
            PCWSTR(operation.as_ptr()),
            PCWSTR(executable.as_ptr()),
            PCWSTR(parameters.as_ptr()),
            None,
            SW_SHOWNORMAL,
        )
    };

    if result.0.addr() <= 32 {
        Err(format!(
            "Administrator elevation was cancelled or failed (ShellExecuteW code {}).",
            result.0.addr()
        ))
    } else {
        Ok(())
    }
}

fn wide(value: impl AsRef<OsStr>) -> Vec<u16> {
    value
        .as_ref()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}
