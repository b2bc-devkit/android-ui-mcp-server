use crate::adb::AdbManager;
use crate::tools::{McpTool, ToolResult};
use serde_json::{Value, json};

pub(super) struct ReversePortTool;

impl ReversePortTool {
    pub(super) fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for ReversePortTool {
    fn name(&self) -> &str {
        "adb_reverse_port"
    }

    fn description(&self) -> &str {
        "Reverse-forward a device port to a local TCP port (adb reverse)."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "serial": { "type": "string", "description": "Device serial to target (required)" },
                "remote": { "type": "string", "description": "Device endpoint spec, e.g. 'tcp:8080'" },
                "local": { "type": "string", "description": "Local endpoint spec, e.g. 'tcp:8080'" }
            },
            "required": ["serial", "remote", "local"]
        })
    }

    async fn execute(&self, args: &Value) -> ToolResult {
        log::trace!("[adb_reverse_port] called with args: {args:?}");
        let serial = match args.get("serial").and_then(serde_json::Value::as_str) {
            Some(s) if !s.is_empty() => s,
            _ => {
                log::error!("[adb_reverse_port] serial is required");
                return ToolResult::err("serial is required");
            }
        };
        let remote = match args.get("remote").and_then(serde_json::Value::as_str) {
            Some(s) if !s.is_empty() => s,
            _ => {
                log::error!("[adb_reverse_port] remote is required");
                return ToolResult::err("remote is required");
            }
        };
        let local = match args.get("local").and_then(serde_json::Value::as_str) {
            Some(s) if !s.is_empty() => s,
            _ => {
                log::error!("[adb_reverse_port] local is required");
                return ToolResult::err("local is required");
            }
        };

        let manager = match AdbManager::new() {
            Ok(m) => m,
            Err(e) => {
                log::error!("[adb_reverse_port] error: {e:?}");
                return ToolResult::err(e);
            }
        };

        // Use the safe adb_client API (manager.reverse_port) which handles
        // the reverse forward via the ADB protocol — never pass remote/local
        // through shell to prevent command injection.
        let result = manager.reverse_port(Some(serial), remote, local);

        let mut data = serde_json::Map::new();
        data.insert("success".into(), json!(result.success));
        if let Some(output) = &result.output {
            data.insert("output".into(), json!(output));
        }
        data.insert("serial".into(), json!(serial));

        if result.success {
            log::trace!("[adb_reverse_port] completed successfully");
            ToolResult::ok(data)
        } else {
            log::error!("[adb_reverse_port] command failed: {:?}", result.error);
            ToolResult {
                success: false,
                error: result.error,
                data,

                ..Default::default()
            }
        }
    }
}
