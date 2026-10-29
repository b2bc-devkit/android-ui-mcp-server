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
