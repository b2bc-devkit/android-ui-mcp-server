//! Process spawning helpers shared by the app and the installer.

/// Windows process creation flag (`CREATE_NO_WINDOW`) that prevents a new
/// console window from being allocated when a GUI-subsystem process spawns
/// a console-subsystem child.
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Build a [`std::process::Command`] that never flashes a console window on
/// Windows.
///
/// GUI-subsystem processes (the Tauri app, the installer) own no console, so
/// Windows allocates a fresh one for every console child — visible as a
/// black window appearing for a frame on each spawn (e.g. `adb`, `taskkill`,
/// `powershell`). `CREATE_NO_WINDOW` suppresses that allocation. On other
/// platforms this returns a plain command unchanged.
pub fn silent_command<S: AsRef<std::ffi::OsStr>>(program: S) -> std::process::Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let mut cmd = std::process::Command::new(program);
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd
    }
    #[cfg(not(windows))]
    {
        std::process::Command::new(program)
    }
}

/// Spawn a command and wait for it with a deadline; kills the child on expiry.
///
/// `Command::output()` cannot be interrupted, so this polls `try_wait` —
/// safe for commands whose expected output fits the pipe buffer mid-wait (a
/// few KiB). Returns `None` on spawn failure, wait error, or timeout;
/// `Some(output)` otherwise (check `output.status` for the exit code).
pub fn command_output_with_timeout(
    program: &std::path::Path,
    args: &[&str],
    timeout: std::time::Duration,
) -> Option<std::process::Output> {
    let mut child = silent_command(program)
        .args(args)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .ok()?;
    let deadline = std::time::Instant::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(Some(_)) => return child.wait_with_output().ok(),
            Ok(None) if std::time::Instant::now() < deadline => {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
            Err(_) => return None,
        }
    }
}
