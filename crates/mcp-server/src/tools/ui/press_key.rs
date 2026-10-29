use crate::tools::{McpTool, ToolResult};
use crate::ui::UiAutomatorBridge;
use serde_json::{Value, json};

pub(super) struct PressKeyTool;

impl PressKeyTool {
    pub(super) fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for PressKeyTool {
    fn name(&self) -> &str {
        "ui_press_key"
    }

    fn description(&self) -> &str {
        "Press an arbitrary Android keycode (e.g. KEYCODE_BACK, KEYCODE_VOLUME_UP, KEYCODE_ENTER)."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "keycode": { "type": "string", "description": "Android keycode to press (e.g. KEYCODE_BACK)" },
                "serial": { "type": "string", "description": "Optional device serial to target when multiple Android devices are connected" }
            },
            "required": ["keycode"]
        })
    }

    async fn execute(&self, args: &Value) -> ToolResult {
        log::trace!("[ui_press_key] called with args: {args:?}");
        let keycode = args
            .get("keycode")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("");
        if keycode.is_empty() {
            log::error!("[ui_press_key] keycode is required");
            return ToolResult::err("keycode is required");
        }
        let serial = args.get("serial").and_then(serde_json::Value::as_str);

        let bridge = match UiAutomatorBridge::new() {
            Ok(b) => b,
            Err(e) => {
                log::error!("[ui_press_key] error: {e:?}");
                return ToolResult::err(e);
            }
        };

        let result = bridge.press_key(serial, keycode);

        let mut data = serde_json::Map::new();
        data.insert("success".into(), json!(result.success));
        if let Some(output) = &result.output {
            data.insert("output".into(), json!(output));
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
            log::trace!("[ui_press_key] completed successfully");
            ToolResult::ok(data)
        } else {
            log::error!("[ui_press_key] command failed: {:?}", result.error);
            ToolResult {
                success: false,
                error: result.error,
                data,

                ..Default::default()
            }
        }
    }
}
