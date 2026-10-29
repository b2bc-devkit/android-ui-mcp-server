use crate::tools::{McpTool, ToolResult};
use crate::ui::UiAutomatorBridge;
use serde_json::{Value, json};

pub(super) struct DismissDialogTool;

impl DismissDialogTool {
    pub(super) fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for DismissDialogTool {
    fn name(&self) -> &str {
        "ui_dismiss_dialog"
    }

    fn description(&self) -> &str {
        "Dismiss a dialog by clicking a button whose text matches (default \"OK\")."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "buttonText": { "type": "string", "description": "Text of the dialog button to click (default \"OK\")" },
                "serial": { "type": "string", "description": "Optional device serial to target when multiple Android devices are connected" }
            },
            "required": []
        })
    }

    async fn execute(&self, args: &Value) -> ToolResult {
        log::trace!("[ui_dismiss_dialog] called with args: {args:?}");
        let button_text = args
            .get("buttonText")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("OK");
        let serial = args.get("serial").and_then(serde_json::Value::as_str);

        let bridge = match UiAutomatorBridge::new() {
            Ok(b) => b,
            Err(e) => {
                log::error!("[ui_dismiss_dialog] error: {e:?}");
                return ToolResult::err(e);
            }
        };

        let result = bridge.click_by_text(serial, button_text);

        let mut data = serde_json::Map::new();
        data.insert("success".into(), json!(result.success));
        data.insert("buttonText".into(), json!(button_text));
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
            log::trace!("[ui_dismiss_dialog] completed successfully");
            ToolResult::ok(data)
        } else {
            log::error!("[ui_dismiss_dialog] command failed: {:?}", result.error);
            ToolResult {
                success: false,
                error: result.error,
                data,

                ..Default::default()
            }
        }
    }
}
