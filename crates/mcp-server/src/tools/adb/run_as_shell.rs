use crate::adb::{AdbManager, validate_package_name};
use crate::tools::{McpTool, ToolResult};
use serde_json::{Value, json};

pub(super) struct RunAsShellTool;

impl RunAsShellTool {
    pub(super) fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for RunAsShellTool {
    fn name(&self) -> &str {
        "adb_run_as_shell"
    }

    fn description(&self) -> &str {
        "Execute a shell command in the context of a debuggable app via `run-as`."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "package": { "type": "string", "description": "Debuggable package name to run as" },
                "command": { "type": "string", "description": "Shell command to execute within the package context" },
                "serial": { "type": "string", "description": "Optional device serial to target when multiple Android devices are connected" }
            },
            "required": ["package", "command"]
        })
    }

    async fn execute(&self, args: &Value) -> ToolResult {
        log::trace!("[adb_run_as_shell] called with args: {args:?}");
        let package = match args.get("package").and_then(serde_json::Value::as_str) {
            Some(p) if !p.is_empty() => p,
            _ => {
                log::error!("[adb_run_as_shell] package is required");
                return ToolResult::err("package is required");
            }
        };
        if let Err(e) = validate_package_name(package) {
            log::error!("[adb_run_as_shell] error: {e:?}");
            return ToolResult::err(e);
        }
        let command = match args.get("command").and_then(serde_json::Value::as_str) {
            Some(c) if !c.is_empty() => c,
            _ => {
                log::error!("[adb_run_as_shell] command is required");
                return ToolResult::err("command is required");
            }
        };
        let serial = args.get("serial").and_then(serde_json::Value::as_str);

        let full_command = format!("run-as {package} sh -c {command:?}");

        let manager = match AdbManager::new() {
            Ok(m) => m,
            Err(e) => {
                log::error!("[adb_run_as_shell] error: {e:?}");
                return ToolResult::err(e);
            }
        };

        let result = manager.shell(serial, &full_command);

        let mut data = serde_json::Map::new();
        data.insert("success".into(), json!(result.success));
        if let Some(output) = &result.output {
            data.insert("output".into(), json!(output));
        }
        if let Some(s) = serial {
            data.insert("serial".into(), json!(s));
        }

        if result.success {
            log::trace!("[adb_run_as_shell] completed successfully");
            ToolResult::ok(data)
        } else {
            log::error!("[adb_run_as_shell] command failed: {:?}", result.error);
            ToolResult {
                success: false,
                error: result.error,
                data,

                ..Default::default()
            }
        }
    }
}
