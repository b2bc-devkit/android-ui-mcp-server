use crate::adb::{validate_package_name, AdbManager};
use crate::tools::{McpTool, ToolResult};
use serde_json::{json, Value};

pub struct SetPermissionTool;

impl SetPermissionTool {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for SetPermissionTool {
    fn name(&self) -> &str {
        "adb_set_permission"
    }

    fn description(&self) -> &str {
        "Grant or revoke a runtime permission for an app via `pm grant` / `pm revoke`."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "package": { "type": "string", "description": "Package name of the app" },
                "permission": { "type": "string", "description": "Permission to grant or revoke (e.g. 'android.permission.CAMERA')" },
                "action": { "type": "string", "description": "Either 'grant' or 'revoke'" },
                "serial": { "type": "string", "description": "Optional device serial to target when multiple Android devices are connected" }
            },
            "required": ["package", "permission", "action"]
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
        let permission = match args.get("permission").and_then(serde_json::Value::as_str) {
            Some(p) if !p.is_empty() => p,
            _ => return ToolResult::err("permission is required"),
        };
        if let Err(e) = validate_package_name(permission) {
            return ToolResult::err(e);
        }
        let action = match args.get("action").and_then(serde_json::Value::as_str) {
            Some(a) if !a.is_empty() => a,
            _ => return ToolResult::err("action is required"),
        };
        if action != "grant" && action != "revoke" {
            return ToolResult::err("action must be 'grant' or 'revoke'");
        }
        let serial = args.get("serial").and_then(serde_json::Value::as_str);

        let manager = match AdbManager::new() {
            Ok(m) => m,
            Err(e) => return ToolResult::err(e),
        };

        let result = manager.shell(serial, &format!("pm {action} {package} {permission}"));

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
