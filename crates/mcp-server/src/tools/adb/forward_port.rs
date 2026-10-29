use crate::adb::AdbManager;
use crate::tools::{McpTool, ToolResult};
use serde_json::{Value, json};

pub(super) struct ForwardPortTool;

impl ForwardPortTool {
    pub(super) fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for ForwardPortTool {
    fn name(&self) -> &str {
        "adb_forward_port"
    }

    fn description(&self) -> &str {
        "Forward a local TCP port to a port on the connected Android device."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "serial": { "type": "string", "description": "Device serial to target (required)" },
                "local": { "type": "string", "description": "Local endpoint spec, e.g. 'tcp:8080'" },
                "remote": { "type": "string", "description": "Device endpoint spec, e.g. 'tcp:8080'" }
            },
            "required": ["serial", "local", "remote"]
        })
    }

    async fn execute(&self, args: &Value) -> ToolResult {
        log::trace!("[adb_forward_port] called with args: {args:?}");
        let serial = match args.get("serial").and_then(serde_json::Value::as_str) {
            Some(s) if !s.is_empty() => s,
            _ => {
                log::error!("[adb_forward_port] serial is required");
                return ToolResult::err("serial is required");
            }
        };
        let local = match args.get("local").and_then(serde_json::Value::as_str) {
            Some(s) if !s.is_empty() => s,
            _ => {
                log::error!("[adb_forward_port] local is required");
                return ToolResult::err("local is required");
            }
        };
        let remote = match args.get("remote").and_then(serde_json::Value::as_str) {
            Some(s) if !s.is_empty() => s,
            _ => {
                log::error!("[adb_forward_port] remote is required");
                return ToolResult::err("remote is required");
            }
        };

        let manager = match AdbManager::new() {
            Ok(m) => m,
            Err(e) => {
                log::error!("[adb_forward_port] error: {e:?}");
                return ToolResult::err(e);
            }
        };

        let result = manager.forward_port(Some(serial), local, remote);

        let mut data = serde_json::Map::new();
        data.insert("success".into(), json!(result.success));
        if let Some(output) = &result.output {
            data.insert("output".into(), json!(output));
        }
        data.insert("serial".into(), json!(serial));

        if result.success {
            log::trace!("[adb_forward_port] completed successfully");
            ToolResult::ok(data)
        } else {
            log::error!("[adb_forward_port] command failed: {:?}", result.error);
            ToolResult {
                success: false,
                error: result.error,
                data,

                ..Default::default()
            }
        }
    }
}
