use crate::adb::{AdbManager, validate_package_name};
use crate::tools::{McpTool, ToolResult};
use serde_json::{Value, json};

pub(super) struct SetPermissionTool;

impl SetPermissionTool {
    pub(super) fn new() -> Self {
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
        log::trace!("[adb_set_permission] called with args: {args:?}");
        let package = match args.get("package").and_then(serde_json::Value::as_str) {
            Some(p) if !p.is_empty() => p,
            _ => {
                log::error!("[adb_set_permission] package is required");
                return ToolResult::err("package is required");
            }
        };
        if let Err(e) = validate_package_name(package) {
            log::error!("[adb_set_permission] error: {e:?}");
            return ToolResult::err(e);
        }
        let permission = match args.get("permission").and_then(serde_json::Value::as_str) {
            Some(p) if !p.is_empty() => p,
            _ => {
                log::error!("[adb_set_permission] permission is required");
                return ToolResult::err("permission is required");
            }
        };
        if let Err(e) = validate_package_name(permission) {
            log::error!("[adb_set_permission] error: {e:?}");
            return ToolResult::err(e);
        }
        let action = match args.get("action").and_then(serde_json::Value::as_str) {
            Some(a) if !a.is_empty() => a,
            _ => {
                log::error!("[adb_set_permission] action is required");
                return ToolResult::err("action is required");
            }
        };
        if action != "grant" && action != "revoke" {
            log::error!("[adb_set_permission] action must be 'grant' or 'revoke'");
            return ToolResult::err("action must be 'grant' or 'revoke'");
        }
        let serial = args.get("serial").and_then(serde_json::Value::as_str);

        let manager = match AdbManager::new() {
            Ok(m) => m,
            Err(e) => {
                log::error!("[adb_set_permission] error: {e:?}");
                return ToolResult::err(e);
            }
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
            log::trace!("[adb_set_permission] completed successfully");
            ToolResult::ok(data)
        } else {
            log::error!("[adb_set_permission] command failed: {:?}", result.error);
            ToolResult {
                success: false,
                error: result.error,
                data,

                ..Default::default()
            }
        }
    }
}
