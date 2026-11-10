use crate::adb::AdbManager;
use crate::tools::{McpTool, ToolResult};
use serde_json::{Value, json};

pub(super) struct BroadcastIntentTool;

impl BroadcastIntentTool {
    pub(super) fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for BroadcastIntentTool {
    fn name(&self) -> &str {
        "adb_broadcast_intent"
    }

    fn description(&self) -> &str {
        "Send a broadcast intent on the connected Android device using `am broadcast`."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "action": { "type": "string", "description": "Intent action to broadcast (e.g. 'com.example.MY_ACTION')" },
                "extra": { "type": "string", "description": "Optional string extra in the form 'key=value' (passed via --es)" },
                "serial": { "type": "string", "description": "Optional device serial to target when multiple Android devices are connected" }
            },
            "required": ["action"]
        })
    }

    async fn execute(&self, args: &Value) -> ToolResult {
        log::trace!("[adb_broadcast_intent] called with args: {args:?}");
        let action = match args.get("action").and_then(serde_json::Value::as_str) {
            Some(a) if !a.is_empty() => a,
            _ => {
                log::error!("[adb_broadcast_intent] action is required");
                return ToolResult::err("action is required");
            }
        };
        // Validate action — only alphanumeric + dot + underscore
        if !action
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_')
        {
            log::error!("[adb_broadcast_intent] Invalid action: {action}");
            return ToolResult::err(format!("Invalid action: {action}"));
        }
        let extra = args.get("extra").and_then(serde_json::Value::as_str);
        let serial = args.get("serial").and_then(serde_json::Value::as_str);

        let mut command = format!("am broadcast -a {action}");
        if let Some(e) = extra {
            // Expect "key=value"; pass as --es key value.
            if let Some((key, value)) = e.split_once('=') {
                // Validate key — only alphanumeric + underscore
                if !key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                    log::error!("[adb_broadcast_intent] Invalid extra key: {key}");
                    return ToolResult::err(format!("Invalid extra key: {key}"));
                }
                // Escape single quotes in value to prevent injection
                let escaped_value = value.replace('\'', "'\\''");
                command.push_str(" --es ");
                command.push_str(key);
                command.push_str(" '");
                command.push_str(&escaped_value);
                command.push('\'');
            } else {
                // No '=' sign — treat the whole string as a key with empty value
                if !e.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                    log::error!("[adb_broadcast_intent] Invalid extra: {e}");
                    return ToolResult::err(format!("Invalid extra: {e}"));
                }
                command.push_str(" --es ");
                command.push_str(e);
                command.push_str(" ''");
            }
        }

        let manager = match AdbManager::new() {
            Ok(m) => m,
            Err(e) => {
                log::error!("[adb_broadcast_intent] error: {e:?}");
                return ToolResult::err(e);
            }
        };

        let result = manager.shell(serial, &command);

        let mut data = serde_json::Map::new();
        data.insert("success".into(), json!(result.success));
        if let Some(output) = &result.output {
            data.insert("output".into(), json!(output));
        }
        if let Some(s) = serial {
            data.insert("serial".into(), json!(s));
        }

        if result.success {
            log::trace!("[adb_broadcast_intent] completed successfully");
            ToolResult::ok(data)
        } else {
            log::error!("[adb_broadcast_intent] command failed: {:?}", result.error);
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
    use crate::testutil::{FakeAdb, FakeDevice, ShellReply};
    use serde_json::json;

    #[tokio::test]
    async fn requires_and_validates_action() {
        let tool = BroadcastIntentTool::new();
        let result = tool.execute(&json!({})).await;
        assert!(!result.success);
        assert_eq!(result.error.as_deref(), Some("action is required"));

        let result = tool.execute(&json!({"action": "bad action!"})).await;
        assert!(!result.success);
        assert!(result.error.unwrap().contains("Invalid action"));
    }

    #[tokio::test]
    async fn validates_extra_key_and_value_forms() {
        let tool = BroadcastIntentTool::new();
        // '=' present but key has illegal chars.
        let result = tool
            .execute(&json!({"action": "com.example.GO", "extra": "bad-key=v"}))
            .await;
        assert!(!result.success);
        assert!(result.error.unwrap().contains("Invalid extra key"));

        // No '=' → whole string is the key; illegal chars rejected.
        let result = tool
            .execute(&json!({"action": "com.example.GO", "extra": "bad key"}))
            .await;
        assert!(!result.success);
        assert!(result.error.unwrap().contains("Invalid extra"));
    }

    #[tokio::test]
    async fn broadcasts_with_key_value_and_bare_key_extras() {
        let fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        fake.shell_text("am broadcast", "Broadcast completed\n");
        let tool = BroadcastIntentTool::new();

        // key=value form (value contains a quote → escaped).
        let result = tool
            .execute(&json!({
                "action": "com.example.GO",
                "extra": "msg=it's",
                "serial": "emu",
            }))
            .await;
        assert!(result.success, "{:?}", result.error);
        assert_eq!(result.data["output"], json!("Broadcast completed\n"));
        assert_eq!(result.data["serial"], json!("emu"));
        assert!(
            fake.requests()
                .iter()
                .any(|r| r.contains("--es msg 'it'\\''s'"))
        );

        // Bare key form → empty value.
        let result = tool
            .execute(&json!({"action": "com.example.GO", "extra": "flag"}))
            .await;
        assert!(result.success, "{:?}", result.error);
        assert!(fake.requests().iter().any(|r| r.contains("--es flag ''")));
    }

    #[tokio::test]
    async fn fails_when_shell_fails() {
        let fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        fake.on_shell(
            Some("emu"),
            "am broadcast",
            ShellReply::fail("no receivers"),
        );
        let tool = BroadcastIntentTool::new();
        let result = tool
            .execute(&json!({"action": "com.example.GO", "serial": "emu"}))
            .await;
        assert!(!result.success);
        assert!(result.error.unwrap().contains("no receivers"));
    }

    #[tokio::test]
    async fn fails_when_manager_unavailable() {
        let _fake = FakeAdb::start_with(vec![FakeDevice::ready("emu")]);
        crate::adb::adb_new_fail_next();
        let tool = BroadcastIntentTool::new();
        let result = tool.execute(&json!({"action": "com.example.GO"})).await;
        crate::adb::adb_new_hook_clear();
        assert!(!result.success);
        assert!(result.error.unwrap().contains("test-injected"));
    }
}
