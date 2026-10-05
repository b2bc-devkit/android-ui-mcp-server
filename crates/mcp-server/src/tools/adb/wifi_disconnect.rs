use crate::adb::AdbManager;
use crate::tools::{McpTool, ToolResult};
use serde_json::{Value, json};

pub struct WifiDisconnectTool;

impl WifiDisconnectTool {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for WifiDisconnectTool {
    fn name(&self) -> &str {
        "adb_wifi_disconnect"
    }

    fn description(&self) -> &str {
        "Disconnect from an Android device over WiFi (adb disconnect <host>:<port>)."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "host": { "type": "string", "description": "IP address or hostname of the device" },
                "port": { "type": "number", "description": "TCP port of the ADB daemon on the device" }
            },
            "required": ["host", "port"]
        })
    }

    async fn execute(&self, args: &Value) -> ToolResult {
        log::trace!("[adb_wifi_disconnect] called with args: {args:?}");
        let host = match args.get("host").and_then(serde_json::Value::as_str) {
            Some(h) if !h.is_empty() => h,
            _ => {
                log::error!("[adb_wifi_disconnect] host is required");
                return ToolResult::err("host is required");
            }
        };
        let Some(port) = args.get("port").and_then(serde_json::Value::as_u64) else {
            log::error!("[adb_wifi_disconnect] port is required");
            return ToolResult::err("port is required");
        };
        if port > u16::MAX as u64 {
            log::error!("[adb_wifi_disconnect] port must be between 0 and 65535");
            return ToolResult::err("port must be between 0 and 65535");
        }

        let manager = match AdbManager::new() {
            Ok(m) => m,
            Err(e) => {
                log::error!("[adb_wifi_disconnect] error: {e:?}");
                return ToolResult::err(e);
            }
        };

        let result = manager.remote_disconnect(host, port as u16);

        let mut data = serde_json::Map::new();
        data.insert("success".into(), json!(result.success));
        if let Some(output) = &result.output {
            data.insert("output".into(), json!(output));
        }

        if result.success {
            log::trace!("[adb_wifi_disconnect] completed successfully");
            ToolResult::ok(data)
        } else {
            log::error!("[adb_wifi_disconnect] command failed: {:?}", result.error);
            ToolResult {
                success: false,
                error: result.error,
                data,

                ..Default::default()
            }
        }
    }
}
