use crate::tools::{McpTool, ToolResult};
use serde_json::{json, Value};

pub struct ScrollTool;

impl ScrollTool {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for ScrollTool {
    fn name(&self) -> &str {
        "pw_scroll"
    }

    fn description(&self) -> &str {
        "Scroll the WebView by relative x and y offsets"
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "x": {
                    "type": "number",
                    "description": "Horizontal scroll offset (default 0)",
                    "default": 0
                },
                "y": {
                    "type": "number",
                    "description": "Vertical scroll offset (default 0)",
                    "default": 0
                },
                "serial": {
                    "type": "string",
                    "description": "Device serial number (optional — uses default device if omitted)"
                }
            },
            "required": []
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
