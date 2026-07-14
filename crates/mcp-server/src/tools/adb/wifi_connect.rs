use crate::adb::AdbManager;
use crate::tools::{McpTool, ToolResult};
use serde_json::{json, Value};

pub struct WifiConnectTool;

impl WifiConnectTool {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for WifiConnectTool {
    fn name(&self) -> &str {
        "adb_wifi_connect"
    }

    fn description(&self) -> &str {
        "Connect to an Android device over WiFi (adb connect <host>:<port>)."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "host": { "type": "string", "description": "IP address or hostname of the device" },
                "port": { "type": "number", "description": "TCP port of the ADB daemon on the device" },
                "serial": { "type": "string", "description": "Optional device serial (unused for connect)" }
            },
            "required": ["host", "port"]
        })
    }

    async fn execute(&self, args: &Value) -> ToolResult {
        let host = match args.get("host").and_then(serde_json::Value::as_str) {
            Some(h) if !h.is_empty() => h,
            _ => return ToolResult::err("host is required"),
        };
        let Some(port) = args.get("port").and_then(serde_json::Value::as_u64) else {
            return ToolResult::err("port is required");
        };
        if port > u16::MAX as u64 {
            return ToolResult::err("port must be between 0 and 65535");
        }

        let manager = match AdbManager::new() {
            Ok(m) => m,
            Err(e) => return ToolResult::err(e),
        };

        let result = manager.remote_connect(host, port as u16);

        let mut data = serde_json::Map::new();
        data.insert("success".into(), json!(result.success));
        if let Some(output) = &result.output {
            data.insert("output".into(), json!(output));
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
