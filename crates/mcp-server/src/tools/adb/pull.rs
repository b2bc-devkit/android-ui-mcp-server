use crate::adb::AdbManager;
use crate::tools::{McpTool, ToolResult};
use serde_json::{Value, json};

pub(super) struct PullTool;

impl PullTool {
    pub(super) fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for PullTool {
    fn name(&self) -> &str {
        "adb_pull"
    }

    fn description(&self) -> &str {
        "Pull a file from the connected Android device to the local machine."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "remotePath": { "type": "string", "description": "Path of the file on the device to pull" },
                "localPath": { "type": "string", "description": "Destination path on the local machine" },
                "serial": { "type": "string", "description": "Optional device serial to target when multiple Android devices are connected" }
            },
            "required": ["remotePath", "localPath"]
        })
    }

    async fn execute(&self, args: &Value) -> ToolResult {
        log::trace!("[adb_pull] called with args: {args:?}");
        let remote_path = match args.get("remotePath").and_then(serde_json::Value::as_str) {
            Some(p) if !p.is_empty() => p,
            _ => {
                log::error!("[adb_pull] remotePath is required");
                return ToolResult::err("remotePath is required");
            }
        };
        let local_path = match args.get("localPath").and_then(serde_json::Value::as_str) {
            Some(p) if !p.is_empty() => p,
            _ => {
                log::error!("[adb_pull] localPath is required");
                return ToolResult::err("localPath is required");
            }
        };

        let serial = args.get("serial").and_then(serde_json::Value::as_str);

        let manager = match AdbManager::new() {
            Ok(m) => m,
            Err(e) => {
                log::error!("[adb_pull] error: {e:?}");
                return ToolResult::err(e);
            }
        };

        let result = manager.pull(serial, remote_path, local_path);

        let mut data = serde_json::Map::new();
        data.insert("success".into(), json!(result.success));
        if let Some(output) = &result.output {
            data.insert("output".into(), json!(output));
        }
        if let Some(s) = serial {
            data.insert("serial".into(), json!(s));
        }

        if result.success {
            log::trace!("[adb_pull] completed successfully");
            ToolResult::ok(data)
        } else {
            log::error!("[adb_pull] command failed: {:?}", result.error);
            ToolResult {
                success: false,
                error: result.error,
                data,

                ..Default::default()
            }
        }
    }
}
