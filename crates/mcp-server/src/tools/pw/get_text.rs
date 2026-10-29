use crate::tools::pw::helpers::{lock_session, require_str};
use crate::tools::{McpTool, ToolResult};
use serde_json::{Value, json};

pub(super) struct GetTextTool;

impl GetTextTool {
    pub(super) fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for GetTextTool {
    fn name(&self) -> &str {
        "pw_get_text"
    }

    fn description(&self) -> &str {
        "Get the text content of an element in the WebView by CSS selector"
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

    async fn execute(&self, args: &Value) -> ToolResult {
        log::trace!("[pw_get_text] called with args: {args:?}");
        let selector = match require_str(args, "selector") {
            Ok(v) => v,
            Err(e) => {
                log::error!("[pw_get_text] error: {e:?}");
                return e;
            }
        };
        let result = match lock_session().await {
            Ok(mut guard) => {
                let session = guard.as_mut().expect("session guard checked");
                session.controller.get_text(selector).await
            }
            Err(e) => {
                log::error!("[pw_get_text] error: {e:?}");
                return e;
            }
        };
        match result {
            Ok(text) => {
                let mut data = serde_json::Map::new();
                data.insert("success".into(), json!(true));
                data.insert("text".into(), json!(text));
                log::trace!("[pw_get_text] completed successfully");
                ToolResult::ok(data)
            }
            Err(e) => {
                log::error!("[pw_get_text] error: {e:?}");
                ToolResult::err(e)
            }
        }
    }
}
