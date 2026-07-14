use crate::tools::{McpTool, ToolResult};
use serde_json::{json, Value};

pub struct GetReactFiberKeyTool;

impl GetReactFiberKeyTool {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for GetReactFiberKeyTool {
    fn name(&self) -> &str {
        "pw_get_react_fiber_key"
    }

    fn description(&self) -> &str {
        "Get the React Fiber key (e.g. __reactFiber$...) for an element by CSS selector"
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "selector": {
                    "type": "string",
                    "description": "CSS selector of the element"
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
