use crate::tools::{McpTool, ToolResult};
use serde_json::{json, Value};

pub struct GetPageInfoTool;

impl GetPageInfoTool {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for GetPageInfoTool {
    fn name(&self) -> &str {
        "pw_get_page_info"
    }

    fn description(&self) -> &str {
        "Get information about the current WebView page (URL, title, readyState)"
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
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
