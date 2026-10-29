use crate::tools::{McpTool, ToolResult};
use crate::ui::UiAutomatorBridge;
use serde_json::{Value, json};

pub(super) struct ClearTextTool;

impl ClearTextTool {
    pub(super) fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for ClearTextTool {
    fn name(&self) -> &str {
        "ui_clear_text"
    }

    fn description(&self) -> &str {
        "Clear text in the currently focused input field on the device."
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
        log::trace!("[ui_clear_text] called with args: {args:?}");
        let serial = args.get("serial").and_then(serde_json::Value::as_str);

        let bridge = match UiAutomatorBridge::new() {
            Ok(b) => b,
            Err(e) => {
                log::error!("[ui_clear_text] error: {e:?}");
                return ToolResult::err(e);
            }
        };

        let result = bridge.clear_text(serial);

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
            log::trace!("[ui_clear_text] completed successfully");
            ToolResult::ok(data)
        } else {
            log::error!("[ui_clear_text] command failed: {:?}", result.error);
            ToolResult {
                success: false,
                error: result.error,
                data,

                ..Default::default()
            }
        }
    }
}
