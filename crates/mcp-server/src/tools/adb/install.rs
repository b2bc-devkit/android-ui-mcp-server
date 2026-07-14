use crate::adb::AdbManager;
use crate::tools::{McpTool, ToolResult};
use serde_json::{json, Value};

pub struct InstallTool;

impl InstallTool {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for InstallTool {
    fn name(&self) -> &str {
        "adb_install"
    }

    fn description(&self) -> &str {
        "Install an APK on the connected Android device."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "apkPath": { "type": "string", "description": "Local path to the APK file to install" },
                "serial": { "type": "string", "description": "Optional device serial to target when multiple Android devices are connected" },
                "replace": { "type": "boolean", "description": "If true, reinstall the app keeping its data (pm install -r)" }
            },
            "required": ["apkPath"]
        })
    }

    async fn execute(&self, args: &Value) -> ToolResult {
        let apk_path = match args.get("apkPath").and_then(serde_json::Value::as_str) {
            Some(p) if !p.is_empty() => p,
            _ => return ToolResult::err("apkPath is required"),
        };

        let serial = args.get("serial").and_then(serde_json::Value::as_str);
        let replace = args
            .get("replace")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false);

        let manager = match AdbManager::new() {
            Ok(m) => m,
            Err(e) => return ToolResult::err(e),
        };

        // Always use the safe adb_client API (manager.install) which handles
        // the APK upload via the ADB protocol — never pass apk_path through
        // shell to prevent command injection.
        // The `replace` flag is handled by the ADB install protocol internally
        // (reinstall is the default behavior of adb_client's install method).
        let _ = replace; // currently unused — adb_client always reinstalls
        let result = manager.install(serial, apk_path);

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
