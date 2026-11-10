use crate::adb::AdbManager;
use crate::tools::{McpTool, ToolResult};
use serde_json::{Value, json};

pub(super) struct StartActivityTool;

impl StartActivityTool {
    pub(super) fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for StartActivityTool {
    fn name(&self) -> &str {
        "adb_start_activity"
    }

    fn description(&self) -> &str {
        "Start an activity on the connected Android device using `am start`."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "component": { "type": "string", "description": "Component name, e.g. 'com.example/.MainActivity'" },
                "action": { "type": "string", "description": "Optional intent action (-a)" },
                "data": { "type": "string", "description": "Optional intent data URI (-d)" },
                "serial": { "type": "string", "description": "Optional device serial to target when multiple Android devices are connected" }
            },
            "required": ["component"]
        })
    }

    async fn execute(&self, args: &Value) -> ToolResult {
        log::trace!("[adb_start_activity] called with args: {args:?}");
        let component = match args.get("component").and_then(serde_json::Value::as_str) {
            Some(c) if !c.is_empty() => c,
            _ => {
                log::error!("[adb_start_activity] component is required");
                return ToolResult::err("component is required");
            }
        };
        // Validate component — must be package/Activity with only safe chars
        if !component
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '/' || c == '$')
        {
            log::error!("[adb_start_activity] Invalid component: {component}");
            return ToolResult::err(format!("Invalid component: {component}"));
        }
        let action = args.get("action").and_then(serde_json::Value::as_str);
        let data = args.get("data").and_then(serde_json::Value::as_str);
        let serial = args.get("serial").and_then(serde_json::Value::as_str);

        let mut command = String::from("am start");
        if let Some(a) = action {
            // Validate action — only alphanumeric + dot + underscore
            if !a
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_')
            {
                log::error!("[adb_start_activity] Invalid action: {a}");
                return ToolResult::err(format!("Invalid action: {a}"));
            }
            command.push_str(" -a ");
            command.push_str(a);
        }
        if let Some(d) = data {
            // Data is a URI — escape single quotes to prevent injection
            let escaped = d.replace('\'', "'\\''");
            command.push_str(" -d '");
            command.push_str(&escaped);
            command.push('\'');
        }
        command.push_str(" -n ");
        command.push_str(component);

        let manager = match AdbManager::new() {
            Ok(m) => m,
            Err(e) => {
                log::error!("[adb_start_activity] error: {e:?}");
                return ToolResult::err(e);
            }
        };

        let result = manager.shell(serial, &command);

        let mut data_map = serde_json::Map::new();
        data_map.insert("success".into(), json!(result.success));
        if let Some(output) = &result.output {
            data_map.insert("output".into(), json!(output));
        }
        if let Some(s) = serial {
            data_map.insert("serial".into(), json!(s));
        }

        if result.success {
            log::trace!("[adb_start_activity] completed successfully");
            ToolResult::ok(data_map)
        } else {
            log::error!("[adb_start_activity] command failed: {:?}", result.error);
            ToolResult {
                success: false,
                error: result.error,
                data: data_map,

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
    use crate::testutil::{FakeAdb, FakeDevice, ShellReply};
    use serde_json::json;

    #[tokio::test]
    async fn requires_and_validates_component() {
        let tool = StartActivityTool::new();
        let result = tool.execute(&json!({})).await;
        assert!(!result.success);
        assert_eq!(result.error.as_deref(), Some("component is required"));

        let result = tool.execute(&json!({"component": "bad;component"})).await;
        assert!(!result.success);
        assert!(result.error.unwrap().contains("Invalid component"));
    }

    #[tokio::test]
    async fn rejects_invalid_action() {
        let tool = StartActivityTool::new();
        let result = tool
            .execute(&json!({
                "component": "com.example/.Main",
                "action": "bad action!",
            }))
            .await;
        assert!(!result.success);
        assert!(result.error.unwrap().contains("Invalid action"));
    }

    #[tokio::test]
    async fn builds_full_command_with_action_and_data() {
        let fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        // component + action + data (with a quote to exercise escaping).
        fake.shell_text(
            "am start -a android.intent.action.VIEW",
            "Started activity\n",
        );
        let tool = StartActivityTool::new();
        let result = tool
            .execute(&json!({
                "component": "com.example/.MainActivity",
                "action": "android.intent.action.VIEW",
                "data": "https://example.com/?q='x'",
                "serial": "emu",
            }))
            .await;
        assert!(result.success, "{:?}", result.error);
        assert_eq!(result.data["output"], json!("Started activity\n"));
        assert_eq!(result.data["serial"], json!("emu"));
        // The `-d` data argument (with escaped quote) made it to the device.
        assert!(
            fake.requests()
                .iter()
                .any(|r| r.contains("-d 'https://example.com/?q='\\''x'\\'''"))
        );
    }

    #[tokio::test]
    async fn component_only_and_shell_failure() {
        let fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        fake.shell_text("am start -n com.example/.Main", "ok\n");
        fake.on_shell(
            Some("emu"),
            "am start -n com.bad/.X",
            ShellReply::fail("activity not found"),
        );
        let tool = StartActivityTool::new();

        let result = tool
            .execute(&json!({"component": "com.example/.Main"}))
            .await;
        assert!(result.success, "{:?}", result.error);
        assert_eq!(result.data["output"], json!("ok\n"));

        let result = tool
            .execute(&json!({"component": "com.bad/.X", "serial": "emu"}))
            .await;
        assert!(!result.success);
        assert!(result.error.unwrap().contains("activity not found"));
    }

    #[tokio::test]
    async fn fails_when_manager_unavailable() {
        let _fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        crate::adb::adb_new_fail_next();
        let tool = StartActivityTool::new();
        let result = tool
            .execute(&json!({"component": "com.example/.Main"}))
            .await;
        crate::adb::adb_new_hook_clear();
        assert!(!result.success);
        assert!(result.error.unwrap().contains("test-injected"));
    }
}
