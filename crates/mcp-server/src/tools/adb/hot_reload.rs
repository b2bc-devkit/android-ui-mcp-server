use crate::adb::{validate_package_name, AdbManager};
use crate::tools::{McpTool, ToolResult};
use serde_json::{json, Value};

pub struct HotReloadTool;

impl HotReloadTool {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for HotReloadTool {
    fn name(&self) -> &str {
        "adb_hot_reload"
    }

    fn description(&self) -> &str {
        "Trigger a hot reload for a running app by broadcasting a RELOAD intent."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "package": { "type": "string", "description": "Package name to reload" },
                "serial": { "type": "string", "description": "Optional device serial to target when multiple Android devices are connected" }
            },
            "required": ["package"]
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
        let serial = args.get("serial").and_then(serde_json::Value::as_str);

        let manager = match AdbManager::new() {
            Ok(m) => m,
            Err(e) => return ToolResult::err(e),
        };

        let command = format!("am broadcast -a com.{package}.RELOAD");
        let result = manager.shell(serial, &command);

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
