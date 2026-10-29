use crate::adb::{AdbManager, validate_package_name};
use crate::tools::{McpTool, ToolResult};
use serde_json::{Value, json};

pub(super) struct GetPermissionsTool;

impl GetPermissionsTool {
    pub(super) fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for GetPermissionsTool {
    fn name(&self) -> &str {
        "adb_get_permissions"
    }

    fn description(&self) -> &str {
        "Get the permissions declared and used by an app (parsed from `dumpsys package`)."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "package": { "type": "string", "description": "Package name to inspect" },
                "serial": { "type": "string", "description": "Optional device serial to target when multiple Android devices are connected" }
            },
            "required": ["package"]
        })
    }

    async fn execute(&self, args: &Value) -> ToolResult {
        log::trace!("[adb_get_permissions] called with args: {args:?}");
        let package = match args.get("package").and_then(serde_json::Value::as_str) {
            Some(p) if !p.is_empty() => p,
            _ => {
                log::error!("[adb_get_permissions] package is required");
                return ToolResult::err("package is required");
            }
        };
        if let Err(e) = validate_package_name(package) {
            log::error!("[adb_get_permissions] error: {e:?}");
            return ToolResult::err(e);
        }
        let serial = args.get("serial").and_then(serde_json::Value::as_str);

        let manager = match AdbManager::new() {
            Ok(m) => m,
            Err(e) => {
                log::error!("[adb_get_permissions] error: {e:?}");
                return ToolResult::err(e);
            }
        };

        let result = manager.shell(serial, &format!("dumpsys package {package}"));

        // Parse the dumpsys output for permission groups.
        let mut requested_permissions: Vec<String> = Vec::new();
        let mut install_permissions: Vec<String> = Vec::new();
        let mut runtime_permissions: Vec<String> = Vec::new();
        if let Some(output) = &result.output {
            let mut in_requested = false;
            let mut in_install = false;
            let mut in_runtime = false;
            for line in output.lines() {
                let trimmed = line.trim();
                if trimmed.starts_with("requested permissions:") {
                    in_requested = true;
                    in_install = false;
                    in_runtime = false;
                    continue;
                }
                if trimmed.starts_with("install permissions:") {
                    in_requested = false;
                    in_install = true;
                    in_runtime = false;
                    continue;
                }
                if trimmed.starts_with("runtime permissions:") {
                    in_requested = false;
                    in_install = false;
                    in_runtime = true;
                    continue;
                }
                // Any other section header (non-indented) resets state.
                if !line.starts_with(' ') && !trimmed.is_empty() {
                    in_requested = false;
                    in_install = false;
                    in_runtime = false;
                    continue;
                }

                if (in_requested || in_install || in_runtime) && trimmed.is_empty() {
                    continue;
                }

                // Permission lines look like: "android.permission.INTERNET: granted=true"
                // or just "android.permission.INTERNET"
                if (in_requested || in_install || in_runtime)
                    && trimmed.starts_with("android.permission.")
                {
                    let perm = trimmed.split(':').next().unwrap_or(trimmed).trim();
                    if !perm.is_empty() {
                        if in_requested {
                            requested_permissions.push(perm.to_string());
                        } else if in_install {
                            install_permissions.push(perm.to_string());
                        } else if in_runtime {
                            runtime_permissions.push(perm.to_string());
                        }
                    }
                }
            }
        }

        let mut data = serde_json::Map::new();
        data.insert("success".into(), json!(result.success));
        if let Some(output) = &result.output {
            data.insert("output".into(), json!(output));
        }
        data.insert("requestedPermissions".into(), json!(requested_permissions));
        data.insert("installPermissions".into(), json!(install_permissions));
        data.insert("runtimePermissions".into(), json!(runtime_permissions));
        if let Some(s) = serial {
            data.insert("serial".into(), json!(s));
        }

        if result.success {
            log::trace!("[adb_get_permissions] completed successfully");
            ToolResult::ok(data)
        } else {
            log::error!("[adb_get_permissions] command failed: {:?}", result.error);
            ToolResult {
                success: false,
                error: result.error,
                data,

                ..Default::default()
            }
        }
    }
}
