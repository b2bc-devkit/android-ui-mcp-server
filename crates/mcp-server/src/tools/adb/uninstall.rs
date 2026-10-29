use crate::adb::{AdbManager, validate_package_name};
use crate::tools::{McpTool, ToolResult};
use serde_json::{Value, json};

pub(super) struct UninstallTool;

impl UninstallTool {
    pub(super) fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for UninstallTool {
    fn name(&self) -> &str {
        "adb_uninstall"
    }

    fn description(&self) -> &str {
        "Uninstall an app from the connected Android device."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "package": { "type": "string", "description": "Package name of the app to uninstall" },
                "serial": { "type": "string", "description": "Optional device serial to target when multiple Android devices are connected" },
                "keepData": { "type": "boolean", "description": "If true, keep data and cache directories (pm uninstall -k)" }
            },
            "required": ["package"]
        })
    }

    async fn execute(&self, args: &Value) -> ToolResult {
        log::trace!("[adb_uninstall] called with args: {args:?}");
        let package = match args.get("package").and_then(serde_json::Value::as_str) {
            Some(p) if !p.is_empty() => p,
            _ => {
                log::error!("[adb_uninstall] package is required");
                return ToolResult::err("package is required");
            }
        };

        let serial = args.get("serial").and_then(serde_json::Value::as_str);
        let keep_data = args
            .get("keepData")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false);

        let manager = match AdbManager::new() {
            Ok(m) => m,
            Err(e) => {
                log::error!("[adb_uninstall] error: {e:?}");
                return ToolResult::err(e);
            }
        };

        // Always use the safe adb_client API (manager.uninstall) which handles
        // the uninstall via the ADB protocol — never pass package through
        // shell to prevent command injection.
        // Note: adb_client's uninstall API doesn't expose the -k flag directly,
        // so if keep_data is true, we fall back to shell with validated input.
        let result = if keep_data {
            // Validate package name to prevent command injection.
            if let Err(e) = validate_package_name(package) {
                log::error!("[adb_uninstall] error: {e:?}");
                return ToolResult::err(e);
            }
            manager.shell(serial, &format!("pm uninstall -k {package}"))
        } else {
            manager.uninstall(serial, package)
        };

        let mut data = serde_json::Map::new();
        data.insert("success".into(), json!(result.success));
        if let Some(output) = &result.output {
            data.insert("output".into(), json!(output));
        }
        if let Some(s) = serial {
            data.insert("serial".into(), json!(s));
        }

        if result.success {
            log::trace!("[adb_uninstall] completed successfully");
            ToolResult::ok(data)
        } else {
            log::error!("[adb_uninstall] command failed: {:?}", result.error);
            ToolResult {
                success: false,
                error: result.error,
                data,

                ..Default::default()
            }
        }
    }
}
