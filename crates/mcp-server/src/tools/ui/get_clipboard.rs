use crate::tools::{McpTool, ToolResult};
use crate::ui::UiAutomatorBridge;
use serde_json::{Value, json};

pub(super) struct GetClipboardTool;

impl GetClipboardTool {
    pub(super) fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for GetClipboardTool {
    fn name(&self) -> &str {
        "ui_get_clipboard"
    }

    fn description(&self) -> &str {
        "Get the current clipboard content from the device."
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
        log::trace!("[ui_get_clipboard] called with args: {args:?}");
        let serial = args.get("serial").and_then(serde_json::Value::as_str);

        let bridge = match UiAutomatorBridge::new() {
            Ok(b) => b,
            Err(e) => {
                log::error!("[ui_get_clipboard] error: {e:?}");
                return ToolResult::err(e);
            }
        };

        let result = bridge.get_clipboard(serial);

        let mut data = serde_json::Map::new();
        data.insert("success".into(), json!(result.success));
        if let Some(output) = &result.output {
            data.insert("output".into(), json!(output));
            if result.success {
                // The clipboard text itself, spelled out for clients that
                // should not have to know which field carries it.
                data.insert("text".into(), json!(output));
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
            log::trace!("[ui_get_clipboard] completed successfully");
            ToolResult::ok(data)
        } else {
            log::error!("[ui_get_clipboard] command failed: {:?}", result.error);
            ToolResult {
                success: false,
                error: result.error,
                data,

                ..Default::default()
            }
        }
    }
}
