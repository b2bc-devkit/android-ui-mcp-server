use crate::tools::{McpTool, ToolResult};
use crate::ui::UiAutomatorBridge;
use serde_json::{Value, json};

pub(super) struct ClickByTextTool;

impl ClickByTextTool {
    pub(super) fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for ClickByTextTool {
    fn name(&self) -> &str {
        "ui_click_by_text"
    }

    fn description(&self) -> &str {
        "Click an element whose text or content-description matches the given string."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "text": { "type": "string", "description": "Text content of the element to click" },
                "serial": { "type": "string", "description": "Optional device serial to target when multiple Android devices are connected" }
            },
            "required": ["text"]
        })
    }

    async fn execute(&self, args: &Value) -> ToolResult {
        log::trace!("[ui_click_by_text] called with args: {args:?}");
        let text = args
            .get("text")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("");
        if text.is_empty() {
            log::error!("[ui_click_by_text] text is required");
            return ToolResult::err("text is required");
        }
        let serial = args.get("serial").and_then(serde_json::Value::as_str);

        let bridge = match UiAutomatorBridge::new() {
            Ok(b) => b,
            Err(e) => {
                log::error!("[ui_click_by_text] error: {e:?}");
                return ToolResult::err(e);
            }
        };

        let result = bridge.click_by_text(serial, text);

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
            log::trace!("[ui_click_by_text] completed successfully");
            ToolResult::ok(data)
        } else {
            log::error!("[ui_click_by_text] command failed: {:?}", result.error);
            ToolResult {
                success: false,
                error: result.error,
                data,

                ..Default::default()
            }
        }
    }
}
