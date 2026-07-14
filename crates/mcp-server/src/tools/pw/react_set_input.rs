use crate::tools::{McpTool, ToolResult};
use serde_json::{json, Value};

pub struct ReactSetInputTool;

impl ReactSetInputTool {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for ReactSetInputTool {
    fn name(&self) -> &str {
        "pw_react_set_input"
    }

    fn description(&self) -> &str {
        "Set the value of a React-controlled input in the WebView, triggering React state updates via Fiber"
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "selector": {
                    "type": "string",
                    "description": "CSS selector of the input element"
                },
                "value": {
                    "type": "string",
                    "description": "Value to set"
                },
                "serial": {
                    "type": "string",
                    "description": "Device serial number (optional — uses default device if omitted)"
                }
            },
            "required": ["selector", "value"]
        })
    }

    async fn execute(&self, _args: &Value) -> ToolResult {
        // TODO: Connect to WebView CDP endpoint via ADB
        // For now, return placeholder — CDP connection requires runtime device context
        let mut data = serde_json::Map::new();
        data.insert("success".into(), json!(false));
        data.insert("error".into(), json!("WebView CDP connection not yet established. This tool requires a connected device with WebView debugging enabled."));
        ToolResult {
            success: false,
            error: Some("WebView CDP connection not yet established".to_string()),
            data,
        }
    }
}
