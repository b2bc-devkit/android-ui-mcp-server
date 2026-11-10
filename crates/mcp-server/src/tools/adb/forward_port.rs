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
    async fn requires_serial_local_and_remote() {
        let tool = ForwardPortTool::new();
        let result = tool.execute(&json!({})).await;
        assert!(!result.success);
        assert_eq!(result.error.as_deref(), Some("serial is required"));

        let result = tool.execute(&json!({"serial": "emu"})).await;
        assert!(!result.success);
        assert_eq!(result.error.as_deref(), Some("local is required"));

        let result = tool
            .execute(&json!({"serial": "emu", "local": "tcp:1"}))
            .await;
        assert!(!result.success);
        assert_eq!(result.error.as_deref(), Some("remote is required"));
    }

    #[tokio::test]
    async fn forwards_and_fails() {
        let fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        let tool = ForwardPortTool::new();

        // `localabstract:` local spec → the fake accepts without binding a
        // real host port (a `tcp:` local would spawn a real listener).
        let result = tool
            .execute(&json!({
                "serial": "emu",
                "local": "localabstract:test",
                "remote": "tcp:9090",
            }))
            .await;
        assert!(result.success, "{:?}", result.error);
        assert_eq!(result.data["serial"], json!("emu"));
        assert_eq!(result.data["success"], json!(true));
        assert!(
            fake.forwards()
                .iter()
                .any(|f| !f.reverse && f.local == "localabstract:test" && f.remote == "tcp:9090")
        );

        // Unknown serial → transport selection fails.
        let result = tool
            .execute(&json!({
                "serial": "nope",
                "local": "tcp:1",
                "remote": "tcp:2",
            }))
            .await;
        assert!(!result.success);
        assert_eq!(result.data["serial"], json!("nope"));
    }

    #[tokio::test]
    async fn fails_when_manager_unavailable() {
        let _fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        crate::adb::adb_new_fail_next();
        let tool = ForwardPortTool::new();
        let result = tool
            .execute(&json!({"serial": "emu", "local": "tcp:1", "remote": "tcp:2"}))
            .await;
        crate::adb::adb_new_hook_clear();
        assert!(!result.success);
        assert!(result.error.unwrap().contains("test-injected"));
    }
}
