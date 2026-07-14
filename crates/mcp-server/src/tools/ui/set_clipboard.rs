use crate::tools::{McpTool, ToolResult};
use crate::ui::UiAutomatorBridge;
use serde_json::{json, Value};

pub struct SetClipboardTool;

impl SetClipboardTool {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for SetClipboardTool {
    fn name(&self) -> &str {
        "ui_set_clipboard"
    }

    fn description(&self) -> &str {
        "Set the clipboard content on the device (via the `clipper` broadcast)."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "text": { "type": "string", "description": "Text to set as the clipboard content" },
                "serial": { "type": "string", "description": "Optional device serial to target when multiple Android devices are connected" }
            },
            "required": ["text"]
        })
    }

    async fn execute(&self, args: &Value) -> ToolResult {
        let text = args
            .get("text")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("");
        if text.is_empty() {
            return ToolResult::err("text is required");
        }
        let serial = args.get("serial").and_then(serde_json::Value::as_str);

        let bridge = match UiAutomatorBridge::new() {
            Ok(b) => b,
            Err(e) => return ToolResult::err(e),
        };

        let result = bridge.set_clipboard(serial, text);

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
            ToolResult::ok(data)
        } else {
            ToolResult {
                success: false,
                error: result.error,
                data,
            }
        }
    }
}
