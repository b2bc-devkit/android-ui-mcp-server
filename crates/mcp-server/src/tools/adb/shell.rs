use crate::adb::{AdbManager, AdbResult};
use crate::tools::{McpTool, ToolResult};
use serde_json::{Value, json};

pub(super) struct ShellTool;

impl ShellTool {
    pub(super) fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for ShellTool {
    fn name(&self) -> &str {
        "adb_shell"
    }

    fn description(&self) -> &str {
        "Execute a shell command on the connected Android device.\n\nCommon commands:\n- pm list packages: List installed packages\n- getprop ro.build.version.sdk: Get Android SDK version\n- dumpsys battery: Get battery info\n- wm size: Get screen resolution\n- settings get system screen_brightness: Get screen brightness"
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "command": { "type": "string", "description": "The shell command to execute" },
                "runAs": { "type": "string", "description": "Optional package name to execute command via `run-as <package>` context" },
                "timeoutMs": { "type": "number", "description": "Optional timeout hint in milliseconds" },
                "serial": { "type": "string", "description": "Optional device serial to target when multiple Android devices are connected" }
            },
            "required": ["command"]
        })
    }

    async fn execute(&self, args: &Value) -> ToolResult {
        log::trace!("[adb_shell] called with args: {args:?}");
        let command = args
            .get("command")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("");
        if command.is_empty() {
            log::error!("[adb_shell] Command is required");
            return ToolResult::err("Command is required");
        }

        let serial = args.get("serial").and_then(serde_json::Value::as_str);
        let run_as = args.get("runAs").and_then(serde_json::Value::as_str);
        log::debug!("[adb_shell] command={command:?} serial={serial:?} run_as={run_as:?}");

        // Validate runAs package name to prevent command injection.
        // The `command` parameter is intentionally passed through as-is
        // because this tool's purpose is to run arbitrary shell commands.
        let command_to_run = if let Some(pkg) = run_as {
            if !pkg
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_')
            {
                log::error!("[adb_shell] Invalid runAs package name: {pkg}");
                return ToolResult::err(format!("Invalid runAs package name: {pkg}"));
            }
            format!("run-as {pkg} sh -c {command:?}")
        } else {
            command.to_string()
        };

        let manager = match AdbManager::new() {
            Ok(m) => m,
            Err(e) => {
                log::error!("[adb_shell] error: {e:?}");
                return ToolResult::err(e);
            }
        };

        // Apply timeout if specified. The underlying adb_client shell_command
        // is blocking, so we run it in a spawn_blocking task with a timeout.
        let timeout_ms = args
            .get("timeoutMs")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(0);
        log::debug!("[adb_shell] timeout_ms={timeout_ms}");
        let result = if timeout_ms > 0 {
            let serial_owned = serial.map(std::string::ToString::to_string);
            let cmd_owned = command_to_run.clone();
            let timeout = std::time::Duration::from_millis(timeout_ms);
            match tokio::time::timeout(
                timeout,
                tokio::task::spawn_blocking(move || {
                    let manager = match AdbManager::new() {
                        Ok(m) => m,
                        Err(e) => return AdbResult::err(e),
                    };
                    manager.shell(serial_owned.as_deref(), &cmd_owned)
                }),
            )
            .await
            {
                Ok(Ok(r)) => r,
                Ok(Err(e)) => AdbResult::err(format!("Task join error: {e}")),
                Err(_) => AdbResult::err(format!("Command timed out after {timeout_ms}ms")),
            }
        } else {
            manager.shell(serial, &command_to_run)
        };

        // Audit log: record all adb_shell invocations for security traceability.
        // The tool intentionally allows arbitrary commands (by design — AI agent tool),
        // but every invocation is logged with the command, serial, and result status.
        log::info!(
            target: "audit::adb_shell",
            "adb_shell invoked: serial={:?} run_as={:?} command={:?} success={}",
            serial,
            run_as,
            command,
            result.success
        );

        let mut data = serde_json::Map::new();
        data.insert("success".into(), json!(result.success));
        if let Some(output) = &result.output {
            data.insert("output".into(), json!(output));
        }
        if let Some(error) = &result.error {
            if result.success {
                data.insert("warning".into(), json!(error));
            } else {
                data.insert("error".into(), json!(error));
            }
        }
        if let Some(s) = serial {
            data.insert("serial".into(), json!(s));
        }
        data.insert("normalizedCommand".into(), json!(command));

        if result.success {
            log::trace!("[adb_shell] completed successfully");
            ToolResult::ok(data)
        } else {
            log::error!("[adb_shell] command failed: {:?}", result.error);
            ToolResult {
                success: false,
                error: result.error,
                data,

                ..Default::default()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::significant_drop_tightening,
        reason = "FakeAdb/EnvGuard/fake_adb_lock are RAII guards that must stay alive for the whole test"
    )]
    use super::*;
    use crate::testutil::{FakeAdb, FakeDevice, ShellReply};
    use serde_json::json;
    use std::time::Duration;

    #[tokio::test]
    async fn rejects_missing_or_empty_command() {
        let tool = ShellTool::new();
        for args in [json!({}), json!({"command": ""}), json!({"command": 42})] {
            let result = tool.execute(&args).await;
            assert!(!result.success);
            assert_eq!(result.error.as_deref(), Some("Command is required"));
        }
    }

    #[tokio::test]
    async fn rejects_invalid_run_as_package() {
        let tool = ShellTool::new();
        let result = tool
            .execute(&json!({"command": "ls", "runAs": "bad;pkg"}))
            .await;
        assert!(!result.success);
        assert!(result.error.unwrap().contains("Invalid runAs package name"));
    }

    #[tokio::test]
    async fn executes_with_run_as_serial_and_output() {
        let fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        // The wrapped command is `run-as com.example.app sh -c "ls"`.
        fake.shell_text("run-as com.example.app", "file1\nfile2\n");
        let tool = ShellTool::new();
        let result = tool
            .execute(&json!({
                "command": "ls",
                "runAs": "com.example.app",
                "serial": "emu",
            }))
            .await;
        assert!(result.success, "{:?}", result.error);
        assert_eq!(result.data["output"], json!("file1\nfile2\n"));
        assert_eq!(result.data["serial"], json!("emu"));
        assert_eq!(result.data["normalizedCommand"], json!("ls"));
        assert_eq!(result.data["success"], json!(true));
    }

    #[tokio::test]
    async fn plain_command_without_optional_args() {
        let fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        fake.shell_text("echo hi", "hello\n");
        let tool = ShellTool::new();
        let result = tool.execute(&json!({"command": "echo hi"})).await;
        assert!(result.success, "{:?}", result.error);
        assert_eq!(result.data["output"], json!("hello\n"));
        assert!(result.data.get("serial").is_none());
        assert!(result.data.get("warning").is_none());
        assert!(result.data.get("error").is_none());
    }

    #[tokio::test]
    async fn fails_when_manager_unavailable() {
        let _fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        crate::adb::adb_new_fail_next();
        let tool = ShellTool::new();
        let result = tool.execute(&json!({"command": "ls"})).await;
        crate::adb::adb_new_hook_clear();
        assert!(!result.success);
        assert!(result.error.unwrap().contains("test-injected"));
    }

    #[tokio::test]
    async fn timeout_paths() {
        let fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        fake.shell_text("echo fast", "fast\n");
        fake.on_shell(
            None,
            "echo slow",
            ShellReply::text("slow\n").delayed(Duration::from_millis(300)),
        );
        let tool = ShellTool::new();

        // Fast command inside the timeout → Ok(Ok(r)).
        let result = tool
            .execute(&json!({"command": "echo fast", "timeoutMs": 10_000}))
            .await;
        assert!(result.success, "{:?}", result.error);

        // `AdbManager::new` panics inside spawn_blocking → JoinError arm.
        // The outer new() consumes the skip; the inner one panics.
        crate::adb::adb_new_panic_after(1);
        let result = tool
            .execute(&json!({"command": "echo whatever", "timeoutMs": 10_000}))
            .await;
        crate::adb::adb_new_hook_clear();
        assert!(!result.success);
        assert!(result.error.unwrap().contains("Task join error"));

        // `AdbManager::new` fails (not panics) inside spawn_blocking → the
        // `Err(e) => AdbResult::err(e)` arm. Outer new() consumes the skip.
        crate::adb::adb_new_fail_after(1);
        let result = tool
            .execute(&json!({"command": "echo whatever", "timeoutMs": 10_000}))
            .await;
        crate::adb::adb_new_hook_clear();
        assert!(!result.success);
        assert!(result.error.unwrap().contains("test-injected"));

        // Slow command → timeout arm.
        let result = tool
            .execute(&json!({"command": "echo slow", "timeoutMs": 1}))
            .await;
        assert!(!result.success);
        assert!(result.error.unwrap().contains("timed out"));
    }

    #[tokio::test]
    async fn surfaces_warning_and_error_keys() {
        let fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        let tool = ShellTool::new();

        // success + error → "warning" key (only reachable via the test hook).
        crate::adb::adb_shell_result_next(
            "emu",
            AdbResult {
                success: true,
                output: Some("partial".to_string()),
                error: Some("soft-fail".to_string()),
            },
        );
        let result = tool
            .execute(&json!({"command": "echo x", "serial": "emu"}))
            .await;
        assert!(result.success, "{:?}", result.error);
        assert_eq!(result.data["warning"], json!("soft-fail"));
        assert!(result.data.get("error").is_none());

        // success=false + error → "error" key + ToolResult failure.
        fake.on_shell(Some("emu"), "boom", ShellReply::fail("device exploded"));
        let result = tool
            .execute(&json!({"command": "boom", "serial": "emu"}))
            .await;
        assert!(!result.success);
        let err = result.error.clone().unwrap();
        assert!(err.contains("device exploded"), "{err}");
        // shell.rs mirrors the error into `data.error` as well.
        assert_eq!(result.data["error"], json!(err));
        assert!(result.data.get("warning").is_none());
        assert_eq!(result.data["serial"], json!("emu"));
    }
}
