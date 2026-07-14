use crate::adb::{validate_package_name, AdbManager};
use crate::tools::{McpTool, ToolResult};
use serde_json::{json, Value};

pub struct RunAsShellTool;

impl RunAsShellTool {
    pub fn new() -> Self {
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
        let package = match args.get("package").and_then(serde_json::Value::as_str) {
            Some(p) if !p.is_empty() => p,
            _ => return ToolResult::err("package is required"),
        };
        if let Err(e) = validate_package_name(package) {
            return ToolResult::err(e);
        }
        let command = match args.get("command").and_then(serde_json::Value::as_str) {
            Some(c) if !c.is_empty() => c,
            _ => return ToolResult::err("command is required"),
        };
        let serial = args.get("serial").and_then(serde_json::Value::as_str);

        let full_command = format!("run-as {package} sh -c {command:?}");

        let manager = match AdbManager::new() {
            Ok(m) => m,
            Err(e) => return ToolResult::err(e),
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
