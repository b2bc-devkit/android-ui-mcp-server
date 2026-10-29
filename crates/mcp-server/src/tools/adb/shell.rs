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
