use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use windows::Win32::UI::Shell::{IsUserAnAdmin, ShellExecuteW};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::PCWSTR;

/// Test hook: when `Some`, [`is_elevated`] reports this value instead of
/// querying the process token. This lets tests exercise both branches of
/// elevation checks deterministically. The value is process-global, so it
/// must only be changed while holding `EnvGuard`. Always compiled (not
/// `cfg(test)`-gated) so both build profiles emit identical code; outside
/// tests it simply stays `None`.
static ELEVATED_OVERRIDE: std::sync::Mutex<Option<bool>> = std::sync::Mutex::new(None);

/// Locks [`ELEVATED_OVERRIDE`], recovering the guard even when the mutex
/// was poisoned by a panicking test. Shared by the reader and the test-only
/// setter so the lock logic exists exactly once.
fn elevated_override_slot() -> std::sync::MutexGuard<'static, Option<bool>> {
    ELEVATED_OVERRIDE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Reads [`ELEVATED_OVERRIDE`].
fn elevated_override() -> Option<bool> {
    *elevated_override_slot()
}

/// Returns `true` when the current process runs with administrator rights.
pub fn is_elevated() -> bool {
    if let Some(value) = elevated_override() {
        return value;
    }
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

    interpret_shell_execute_result(result.0.addr())
}

/// Maps a `ShellExecuteW` return value to a result: values `<= 32` are
/// Windows error codes (e.g. `SE_ERR_FNF`, `SE_ERR_ACCESSDENIED`, or the
/// UAC-prompt cancellation code).
fn interpret_shell_execute_result(code: usize) -> Result<(), String> {
    if code <= 32 {
        Err(format!(
            "Administrator elevation was cancelled or failed (ShellExecuteW code {code})."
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

/// Sets the [`ELEVATED_OVERRIDE`] value for the duration of a test.
///
/// The guard resets the override to "unset" on drop, so it is panic-safe.
/// Callers must hold `EnvGuard` — the override is process-global state.
#[cfg(test)]
pub(crate) struct ElevatedOverrideGuard;

#[cfg(test)]
impl ElevatedOverrideGuard {
    /// Report `elevated` from [`is_elevated`] until the guard is dropped.
    #[expect(
        clippy::fn_params_excessive_bools,
        reason = "a plain bool is the clearest API for a test-only guard"
    )]
    pub(crate) fn new(elevated: bool) -> Self {
        set_elevated_override(Some(elevated));
        Self
    }
}

#[cfg(test)]
impl Drop for ElevatedOverrideGuard {
    fn drop(&mut self) {
        set_elevated_override(None);
    }
}

#[cfg(test)]
fn set_elevated_override(value: Option<bool>) {
    *elevated_override_slot() = value;
}

/// Queries the real elevation state, bypassing [`ELEVATED_OVERRIDE`]. Test
/// code uses this to tell whether HKLM operations would genuinely succeed.
#[cfg(test)]
pub(crate) fn is_elevated_real() -> bool {
    // SAFETY: `IsUserAnAdmin` is a standard WinAPI call with no preconditions.
    unsafe { IsUserAnAdmin().as_bool() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsStr;

    #[test]
    fn is_elevated_is_callable() {
        // Serialized via EnvGuard: every ElevatedOverrideGuard user also
        // holds EnvGuard, so while we hold it no override can be installed
        // and `is_elevated` must reach the real `IsUserAnAdmin` call.
        let _guard = crate::testutil::EnvGuard::new();
        // The result depends on the test runner's privileges; just exercise
        // the WinAPI call and assert it is consistent within the process.
        assert_eq!(is_elevated(), is_elevated());
    }

    #[test]
    fn wide_produces_nul_terminated_utf16() {
        let encoded = wide("abc");
        assert_eq!(encoded, vec![97, 98, 99, 0]);

        let encoded = wide(OsStr::new("aéb"));
        // 'a' = 97, 'é' (U+00E9) = 233, 'b' = 98, NUL terminator = 0.
        assert_eq!(encoded, vec![97, 233, 98, 0]);
    }

    #[test]
    fn interpret_shell_execute_result_maps_error_codes() {
        let error = interpret_shell_execute_result(2).unwrap_err();
        assert!(error.contains("ShellExecuteW code 2"));
        assert!(interpret_shell_execute_result(0).is_err());
        assert!(interpret_shell_execute_result(31).is_err());
        assert!(interpret_shell_execute_result(32).is_err());
        assert!(interpret_shell_execute_result(33).is_ok());
    }

    #[test]
    fn relaunch_elevated_fails_for_missing_executable() {
        // A nonexistent image makes ShellExecuteW fail during file
        // resolution, before any UAC prompt can appear.
        let error = relaunch_elevated(
            Path::new("C:\\mcp-common-tests\\definitely\\missing\\app.exe"),
            "--uninstall",
        )
        .unwrap_err();
        assert!(error.contains("elevation was cancelled or failed"));
    }
}
