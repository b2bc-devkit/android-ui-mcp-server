use crate::install::InstallRequest;
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use windows::core::PCWSTR;
use windows::Win32::UI::Shell::{IsUserAnAdmin, ShellExecuteW};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

pub fn is_elevated() -> bool {
    unsafe { IsUserAnAdmin().as_bool() }
}

pub fn write_resume_request(request: &InstallRequest) -> Result<PathBuf, String> {
    let timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|e| format!("Failed to create resume request timestamp: {e}"))?
        .as_millis();
    let path = std::env::temp_dir().join(format!(
        "android-ui-mcp-installer-resume-{}-{timestamp}.json",
        std::process::id()
    ));
    let json = serde_json::to_vec(request)
        .map_err(|e| format!("Failed to serialize install request: {e}"))?;
    std::fs::write(&path, json).map_err(|e| format!("Failed to save install request: {e}"))?;
    Ok(path)
}

pub fn take_resume_request() -> Result<Option<InstallRequest>, String> {
    let args: Vec<String> = std::env::args().collect();
    let Some(path) = args
        .windows(2)
        .find(|pair| pair[0] == "--resume-install")
        .map(|pair| PathBuf::from(&pair[1]))
    else {
        return Ok(None);
    };

    // Validate the path is within the temp directory to prevent reading
    // arbitrary files via the --resume-install argument.
    let temp_dir = std::env::temp_dir();
    let canonical_temp = temp_dir.canonicalize().unwrap_or_else(|_| temp_dir.clone());
    let canonical_path = path
        .canonicalize()
        .map_err(|e| format!("Failed to resolve resume request path: {e}"))?;
    if !canonical_path.starts_with(&canonical_temp) {
        return Err("Resume request path must be within the temp directory".to_string());
    }

    // Read from the canonical path (not the original) to avoid TOCTOU:
    // an attacker could replace the file with a symlink after canonicalize
    // but before read.
    let json = std::fs::read(&canonical_path)
        .map_err(|e| format!("Failed to read resumed install request: {e}"))?;
    let request = serde_json::from_slice(&json)
        .map_err(|e| format!("Failed to parse resumed install request: {e}"))?;
    let _ = std::fs::remove_file(&canonical_path);
    Ok(Some(request))
}

pub fn relaunch_installer_elevated(request: &InstallRequest) -> Result<(), String> {
    let state_path = write_resume_request(request)?;
    let parameters = format!("--resume-install \"{}\"", state_path.display());
    match shell_execute_runas(
        &std::env::current_exe().map_err(|e| e.to_string())?,
        &parameters,
    ) {
        Ok(()) => Ok(()),
        Err(error) => {
            let _ = std::fs::remove_file(state_path);
            Err(error)
        }
    }
}

pub fn relaunch_uninstaller_elevated(args: &[String]) -> Result<(), String> {
    let parameters = args
        .iter()
        .skip(1)
        .map(|arg| quote_windows_argument(arg))
        .collect::<Vec<_>>()
        .join(" ");
    shell_execute_runas(
        &std::env::current_exe().map_err(|e| e.to_string())?,
        &parameters,
    )
}

fn shell_execute_runas(executable: &Path, parameters: &str) -> Result<(), String> {
    let operation = wide("runas");
    let executable = wide(executable.as_os_str());
    let parameters = wide(parameters);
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

    if result.0 as isize <= 32 {
        Err(format!(
            "Administrator elevation was cancelled or failed (ShellExecuteW code {}).",
            result.0 as isize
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

fn quote_windows_argument(value: &str) -> String {
    // No quoting needed if no special characters.
    if !value.contains([' ', '\t', '"']) {
        return value.to_string();
    }

    // Follow the Windows command-line quoting rules:
    // - Wrap in double quotes
    // - Escape backslashes that precede a quote or the closing quote
    // - Escape double quotes with a backslash
    let mut quoted = String::with_capacity(value.len() + 2);
    quoted.push('"');

    let mut backslashes = 0u32;
    for c in value.chars() {
        match c {
            '\\' => {
                backslashes += 1;
                quoted.push(c);
            }
            '"' => {
                // Double the backslashes before the quote, then add one more.
                for _ in 0..backslashes {
                    quoted.push('\\');
                }
                quoted.push('\\');
                quoted.push('"');
                backslashes = 0;
            }
            _ => {
                backslashes = 0;
                quoted.push(c);
            }
        }
    }

    // Double trailing backslashes before the closing quote.
    for _ in 0..backslashes {
        quoted.push('\\');
    }

    quoted.push('"');
    quoted
}
