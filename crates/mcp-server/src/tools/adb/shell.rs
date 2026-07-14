use crate::adb::AdbManager;
use crate::tools::{McpTool, ToolResult};
use serde_json::{json, Value};

pub struct ShellTool;

impl ShellTool {
    pub fn new() -> Self {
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
        let command = args
            .get("command")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("");
        if command.is_empty() {
            return ToolResult::err("Command is required");
        }

        let serial = args.get("serial").and_then(serde_json::Value::as_str);
        let run_as = args.get("runAs").and_then(serde_json::Value::as_str);

        // Validate runAs package name to prevent command injection.
        // The `command` parameter is intentionally passed through as-is
        // because this tool's purpose is to run arbitrary shell commands.
        let command_to_run = if let Some(pkg) = run_as {
            if !pkg
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_')
            {
                return ToolResult::err(format!("Invalid runAs package name: {pkg}"));
            }
            format!("run-as {pkg} sh -c {command:?}")
        } else {
            command.to_string()
        };

        let manager = match AdbManager::new() {
            Ok(m) => m,
            Err(e) => return ToolResult::err(e),
        };

        let result = manager.shell(serial, &command_to_run);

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
            ToolResult::ok(data)
        } else {
            ToolResult {
                success: false,
                error: result.error,
                data,
            }
        }
    }
}
