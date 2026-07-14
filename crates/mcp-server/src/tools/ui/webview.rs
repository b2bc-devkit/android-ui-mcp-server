use crate::tools::{McpTool, ToolResult};
use serde_json::{json, Value};

pub struct WebviewTool;

impl WebviewTool {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for WebviewTool {
    fn name(&self) -> &str {
        "ui_webview"
    }

    fn description(&self) -> &str {
        "Delegate a WebView action to the CDP/Playwright controller. NOTE: The CDP bridge is not yet wired up in the Rust build; a placeholder is returned."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "action": { "type": "string", "description": "WebView action to perform (e.g. eval, click, scroll, getUrl)" },
                "serial": { "type": "string", "description": "Optional device serial to target when multiple Android devices are connected" }
            },
            "required": ["action"]
        })
    }

    async fn execute(&self, args: &Value) -> ToolResult {
        let action = args
            .get("action")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("");
        if action.is_empty() {
            return ToolResult::err("action is required");
        }
        let serial = args.get("serial").and_then(serde_json::Value::as_str);

        let mut data = serde_json::Map::new();
        data.insert("action".into(), json!(action));
        data.insert(
            "message".into(),
            json!("WebView CDP/Playwright controller not yet implemented in the Rust build. The action was acknowledged but not executed."),
        );
        if let Some(s) = serial {
            data.insert("serial".into(), json!(s));
        }
        ToolResult {
            success: false,
            error: Some("WebView CDP bridge not yet wired up".to_string()),
            data,
        }
    }
}
