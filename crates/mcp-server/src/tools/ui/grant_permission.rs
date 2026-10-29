use crate::adb::AdbManager;
use crate::tools::{McpTool, ToolResult};
use serde_json::{Value, json};

pub(super) struct GrantPermissionTool;

impl GrantPermissionTool {
    pub(super) fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for GrantPermissionTool {
    fn name(&self) -> &str {
        "ui_grant_permission"
    }

    fn description(&self) -> &str {
        "Grant a runtime permission to an app via `pm grant <package> <permission>`."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "package": { "type": "string", "description": "Package name to grant the permission to" },
                "permission": { "type": "string", "description": "Permission to grant (e.g. android.permission.ACCESS_FINE_LOCATION)" },
                "serial": { "type": "string", "description": "Optional device serial to target when multiple Android devices are connected" }
            },
            "required": ["package", "permission"]
        })
    }

    async fn execute(&self, args: &Value) -> ToolResult {
        log::trace!("[ui_grant_permission] called with args: {args:?}");
        let package = args
            .get("package")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("");
        let permission = args
            .get("permission")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("");
        if package.is_empty() {
            log::error!("[ui_grant_permission] package is required");
            return ToolResult::err("package is required");
        }
        if permission.is_empty() {
            log::error!("[ui_grant_permission] permission is required");
            return ToolResult::err("permission is required");
        }
        // Validate package and permission names to prevent command injection
        // via the shell (pm grant runs inside `adb shell sh -c ...`).
        let safe = |s: &str| {
            s.chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_')
        };
        if !safe(package) {
            log::error!("[ui_grant_permission] Invalid package name: {package}");
            return ToolResult::err(format!("Invalid package name: {package}"));
        }
        if !safe(permission) {
            log::error!("[ui_grant_permission] Invalid permission name: {permission}");
            return ToolResult::err(format!("Invalid permission name: {permission}"));
        }
        let serial = args.get("serial").and_then(serde_json::Value::as_str);

        let manager = match AdbManager::new() {
            Ok(m) => m,
            Err(e) => {
                log::error!("[ui_grant_permission] error: {e:?}");
                return ToolResult::err(e);
            }
        };

        let command = format!("pm grant {package} {permission}");
        let result = manager.shell(serial, &command);

        let mut data = serde_json::Map::new();
        data.insert("success".into(), json!(result.success));
        data.insert("package".into(), json!(package));
        data.insert("permission".into(), json!(permission));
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

        if result.success {
            log::trace!("[ui_grant_permission] completed successfully");
            ToolResult::ok(data)
        } else {
            log::error!("[ui_grant_permission] command failed: {:?}", result.error);
            ToolResult {
                success: false,
                error: result.error,
                data,

                ..Default::default()
            }
        }
    }
}
