use crate::adb::AdbManager;
use crate::tools::{McpTool, ToolResult};
use serde_json::{Value, json};

pub(super) struct WifiConnectTool;

impl WifiConnectTool {
    pub(super) fn new() -> Self {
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
        log::trace!("[adb_wifi_connect] called with args: {args:?}");
        let host = match args.get("host").and_then(serde_json::Value::as_str) {
            Some(h) if !h.is_empty() => h,
            _ => {
                log::error!("[adb_wifi_connect] host is required");
                return ToolResult::err("host is required");
            }
        };
        let Some(port) = args.get("port").and_then(serde_json::Value::as_u64) else {
            log::error!("[adb_wifi_connect] port is required");
            return ToolResult::err("port is required");
        };
        if port > u64::from(u16::MAX) {
            log::error!("[adb_wifi_connect] port must be between 0 and 65535");
            return ToolResult::err("port must be between 0 and 65535");
        }

        let manager = match AdbManager::new() {
            Ok(m) => m,
            Err(e) => {
                log::error!("[adb_wifi_connect] error: {e:?}");
                return ToolResult::err(e);
            }
        };

        let result = manager.remote_connect(host, u16::try_from(port).unwrap_or(u16::MAX));

        let mut data = serde_json::Map::new();
        data.insert("success".into(), json!(result.success));
        if let Some(output) = &result.output {
            data.insert("output".into(), json!(output));
        }

        if result.success {
            log::trace!("[adb_wifi_connect] completed successfully");
            ToolResult::ok(data)
        } else {
            log::error!("[adb_wifi_connect] command failed: {:?}", result.error);
            ToolResult {
                success: false,
                error: result.error,
                data,

                ..Default::default()
            }
        }
    }
}
