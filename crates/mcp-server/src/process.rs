//! Process spawning helpers shared by the MCP server modules.

/// Windows process creation flag (`CREATE_NO_WINDOW`) that prevents a new
/// console window from being allocated when a GUI-subsystem process spawns
/// a console-subsystem child.
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Build a [`std::process::Command`] that never flashes a console window on
/// Windows.
///
/// GUI-subsystem processes (the Tauri app) own no console, so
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
        // A `try_wait` error is treated like "still running": keep polling
        // until the deadline, then kill the child instead of leaking it.
        if let Ok(Some(_)) = child.try_wait() {
            return child.wait_with_output().ok();
        }
        if std::time::Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

#[cfg(test)]
mod tests {
    #![expect(
        clippy::significant_drop_tightening,
        reason = "EnvGuard is an RAII test guard and must restore process env only at test scope end"
    )]
    use super::*;
    use std::ffi::OsStr;
    use std::path::Path;
    use std::time::Duration;

    #[test]
    fn silent_command_returns_command_for_program() {
        let cmd = silent_command("mcp-server-not-a-real-program");
        assert_eq!(
            cmd.get_program(),
            OsStr::new("mcp-server-not-a-real-program")
        );
    }

    #[test]
    fn command_output_with_timeout_returns_none_on_spawn_failure() {
        let missing = Path::new("mcp-server-definitely-missing-binary");
        assert!(command_output_with_timeout(missing, &[], Duration::from_secs(5)).is_none());
    }

    #[test]
    fn command_output_with_timeout_collects_fast_exiting_command() {
        // Serialized with the timeout tests: `FAIL_TRY_WAIT` is
        // process-global and must not leak into this run.
        let _guard = crate::testutil::EnvGuard::new();
        let exe = std::env::current_exe().unwrap();
        // The test binary exits immediately when the filter matches nothing.
        let output = command_output_with_timeout(
            &exe,
            &["no_such_test_filter_zzz"],
            Duration::from_secs(30),
        );
        let output = output.expect("test binary should exit quickly");
        assert!(output.status.success());
    }

    /// Sleep helper spawned (and killed) by
    /// `command_output_with_timeout_kills_slow_command`. It sleeps only when
    /// the `MCP_SERVER_SLEEP_HELPER` marker is present in the environment —
    /// the parent test sets it so the spawned child actually sleeps; without
    /// the marker this test returns immediately during normal runs.
    #[test]
    fn sleeper_for_timeout_test() {
        let _guard = crate::testutil::EnvGuard::new();
        let seconds = std::env::var_os("MCP_SERVER_SLEEP_HELPER").map_or(0, |_| 30);
        std::thread::sleep(Duration::from_secs(seconds));
    }

    #[test]
    fn command_output_with_timeout_kills_slow_command() {
        let mut env = crate::testutil::EnvGuard::new();
        env.set("MCP_SERVER_SLEEP_HELPER", "1");
        let exe = std::env::current_exe().unwrap();
        let output = command_output_with_timeout(
            &exe,
            &["--exact", "process::tests::sleeper_for_timeout_test"],
            Duration::from_millis(300),
        );
        assert!(output.is_none());
    }
}
