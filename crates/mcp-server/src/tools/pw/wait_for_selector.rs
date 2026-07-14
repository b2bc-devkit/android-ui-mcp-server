use crate::tools::{McpTool, ToolResult};
use serde_json::{json, Value};

pub struct WaitForSelectorTool;

impl WaitForSelectorTool {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for WaitForSelectorTool {
    fn name(&self) -> &str {
        "pw_wait_for_selector"
    }

    fn description(&self) -> &str {
        "Wait for an element matching the CSS selector to appear in the WebView"
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "selector": {
                    "type": "string",
                    "description": "CSS selector to wait for"
                },
                "timeoutMs": {
                    "type": "number",
                    "description": "Maximum time to wait in milliseconds (default 5000)",
                    "default": 5000
                },
                "serial": {
                    "type": "string",
                    "description": "Device serial number (optional — uses default device if omitted)"
                }
            },
            "required": ["selector"]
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
