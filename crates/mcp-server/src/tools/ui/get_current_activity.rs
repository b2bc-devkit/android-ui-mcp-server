use crate::tools::{McpTool, ToolResult};
use crate::ui::UiAutomatorBridge;
use serde_json::{Value, json};

pub(super) struct GetCurrentActivityTool;

impl GetCurrentActivityTool {
    pub(super) fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for GetCurrentActivityTool {
    fn name(&self) -> &str {
        "ui_get_current_activity"
    }

    fn description(&self) -> &str {
        "Get the currently focused activity/window on the device (via `dumpsys window`)."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "serial": { "type": "string", "description": "Optional device serial to target when multiple Android devices are connected" }
            },
            "required": []
        })
    }

    async fn execute(&self, args: &Value) -> ToolResult {
        log::trace!("[ui_get_current_activity] called with args: {args:?}");
        let serial = args.get("serial").and_then(serde_json::Value::as_str);

        let bridge = match UiAutomatorBridge::new() {
            Ok(b) => b,
            Err(e) => {
                log::error!("[ui_get_current_activity] error: {e:?}");
                return ToolResult::err(e);
            }
        };

        // get_current_activity does synchronous ADB I/O; run it in a blocking
        // task so we don't stall the async runtime.
        let bridge = std::sync::Arc::new(bridge);
        let serial_owned = serial.map(str::to_string);
        let result = tokio::task::spawn_blocking(move || {
            bridge.get_current_activity(serial_owned.as_deref())
        })
        .await
        .unwrap_or_else(|e| crate::adb::AdbResult::err(format!("spawn_blocking join error: {e}")));

        let mut data = serde_json::Map::new();
        data.insert("success".into(), json!(result.success));
        if let Some(output) = &result.output {
            data.insert("output".into(), json!(output));
            // Try to extract the focused activity line.
            let activity = output.lines().find_map(|line| {
                let trimmed = line.trim();
                if trimmed.contains("mCurrentFocus") || trimmed.contains("mFocusedApp") {
                    Some(trimmed.to_string())
                } else {
                    None
                }
            });
            if let Some(a) = activity {
                data.insert("activity".into(), json!(a));
            }
        }
        if let Some(error) = &result.error {
            if result.success {
                data.insert("warning".into(), json!(error));
            } else {
                data.insert("error".into(), json!(error));
            }
        }
        if let Some(s) = serial {
            data.insert("serial".into(), json!(s));
        }

        if result.success {
            log::trace!("[ui_get_current_activity] completed successfully");
            ToolResult::ok(data)
        } else {
            log::error!(
                "[ui_get_current_activity] command failed: {:?}",
                result.error
            );
            ToolResult {
                success: false,
                error: result.error,
                data,

                ..Default::default()
            }
        }
    }
}
