use crate::tools::{McpTool, ToolResult};
use serde_json::{json, Value};

pub struct PollEvalTool;

impl PollEvalTool {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for PollEvalTool {
    fn name(&self) -> &str {
        "pw_poll_eval"
    }

    fn description(&self) -> &str {
        "Poll a JavaScript expression in the WebView until it returns a truthy value or times out"
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "expression": {
                    "type": "string",
                    "description": "JavaScript expression to poll"
                },
                "timeoutMs": {
                    "type": "number",
                    "description": "Maximum time to wait in milliseconds (default 5000)",
                    "default": 5000
                },
                "intervalMs": {
                    "type": "number",
                    "description": "Polling interval in milliseconds (default 500)",
                    "default": 500
                },
                "serial": {
                    "type": "string",
                    "description": "Device serial number (optional — uses default device if omitted)"
                }
            },
            "required": ["expression"]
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
