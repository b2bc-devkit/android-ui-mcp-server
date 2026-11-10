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

#[cfg(test)]
mod tests {
    #![allow(
        clippy::significant_drop_tightening,
        reason = "FakeAdb/EnvGuard/fake_adb_lock are RAII guards that must stay alive for the whole test"
    )]
    use super::*;
    use crate::testutil::{FakeAdb, FakeDevice};
    use serde_json::json;

    #[tokio::test]
    async fn requires_host_and_valid_port() {
        let tool = WifiConnectTool::new();
        let result = tool.execute(&json!({})).await;
        assert!(!result.success);
        assert_eq!(result.error.as_deref(), Some("host is required"));

        let result = tool.execute(&json!({"host": "10.0.0.1"})).await;
        assert!(!result.success);
        assert_eq!(result.error.as_deref(), Some("port is required"));

        let result = tool
            .execute(&json!({"host": "10.0.0.1", "port": 70000}))
            .await;
        assert!(!result.success);
        assert_eq!(
            result.error.as_deref(),
            Some("port must be between 0 and 65535")
        );
    }

    #[tokio::test]
    async fn connects_and_reports_failure() {
        let fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        let tool = WifiConnectTool::new();

        let result = tool
            .execute(&json!({"host": "10.0.0.9", "port": 5555}))
            .await;
        assert!(result.success, "{:?}", result.error);
        assert_eq!(result.data["success"], json!(true));
        assert!(fake.saw_request("host:connect:10.0.0.9:5555"));

        // Non-IPv4 host → manager-side validation error.
        let result = tool
            .execute(&json!({"host": "not_an_ip!", "port": 5555}))
            .await;
        assert!(!result.success);
        assert!(result.error.unwrap().contains("Invalid host"));

        // Device rejects the connect → failure result.
        fake.set_connect_reply(Some("cannot connect to 10.0.0.1:1".to_string()));
        let result = tool.execute(&json!({"host": "10.0.0.1", "port": 1})).await;
        assert!(!result.success);
    }

    #[tokio::test]
    async fn fails_when_manager_unavailable() {
        let _fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        crate::adb::adb_new_fail_next();
        let tool = WifiConnectTool::new();
        let result = tool
            .execute(&json!({"host": "10.0.0.1", "port": 5555}))
            .await;
        crate::adb::adb_new_hook_clear();
        assert!(!result.success);
        assert!(result.error.unwrap().contains("test-injected"));
    }
}
