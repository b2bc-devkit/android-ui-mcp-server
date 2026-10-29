use crate::adb::AdbManager;
use crate::tools::{McpTool, ToolResult};
use serde_json::{Value, json};

pub(super) struct PushTool;

impl PushTool {
    pub(super) fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for PushTool {
    fn name(&self) -> &str {
        "adb_push"
    }

    fn description(&self) -> &str {
        "Push a local file to the connected Android device."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "localPath": { "type": "string", "description": "Local path of the file to push" },
                "remotePath": { "type": "string", "description": "Destination path on the device" },
                "serial": { "type": "string", "description": "Optional device serial to target when multiple Android devices are connected" }
            },
            "required": ["localPath", "remotePath"]
        })
    }

    async fn execute(&self, args: &Value) -> ToolResult {
        log::trace!("[adb_push] called with args: {args:?}");
        let local_path = match args.get("localPath").and_then(serde_json::Value::as_str) {
            Some(p) if !p.is_empty() => p,
            _ => {
                log::error!("[adb_push] localPath is required");
                return ToolResult::err("localPath is required");
            }
        };
        let remote_path = match args.get("remotePath").and_then(serde_json::Value::as_str) {
            Some(p) if !p.is_empty() => p,
            _ => {
                log::error!("[adb_push] remotePath is required");
                return ToolResult::err("remotePath is required");
            }
        };

        let serial = args.get("serial").and_then(serde_json::Value::as_str);

        let manager = match AdbManager::new() {
            Ok(m) => m,
            Err(e) => {
                log::error!("[adb_push] error: {e:?}");
                return ToolResult::err(e);
            }
        };

        let result = manager.push(serial, local_path, remote_path);

        let mut data = serde_json::Map::new();
        data.insert("success".into(), json!(result.success));
        if let Some(output) = &result.output {
            data.insert("output".into(), json!(output));
        }
        if let Some(s) = serial {
            data.insert("serial".into(), json!(s));
        }

        if result.success {
            log::trace!("[adb_push] completed successfully");
            ToolResult::ok(data)
        } else {
            log::error!("[adb_push] command failed: {:?}", result.error);
            ToolResult {
                success: false,
                error: result.error,
                data,

                ..Default::default()
            }
        }
    }
}
