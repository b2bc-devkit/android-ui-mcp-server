use crate::tools::pw::helpers::{lock_session, require_str};
use crate::tools::{McpTool, ToolResult};
use serde_json::{Value, json};

pub(super) struct ScrollIntoViewTool;

impl ScrollIntoViewTool {
    pub(super) fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for ScrollIntoViewTool {
    fn name(&self) -> &str {
        "pw_scroll_into_view"
    }

    fn description(&self) -> &str {
        "Scroll an element into view in the WebView by CSS selector"
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "selector": {
                    "type": "string",
                    "description": "CSS selector of the element to scroll into view"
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
        log::trace!("[pw_scroll_into_view] called with args: {args:?}");
        let selector = match require_str(args, "selector") {
            Ok(v) => v,
            Err(e) => {
                log::error!("[pw_scroll_into_view] error: {e:?}");
                return e;
            }
        };
        let result = match lock_session().await {
            Ok(mut guard) => {
                let session = guard.as_mut().expect("session guard checked");
                session.controller.scroll_into_view(selector).await
            }
            Err(e) => {
                log::error!("[pw_scroll_into_view] error: {e:?}");
                return e;
            }
        };
        match result {
            Ok(()) => {
                let mut data = serde_json::Map::new();
                data.insert("success".into(), json!(true));
                data.insert(
                    "message".into(),
                    json!(format!("Scrolled '{selector}' into view")),
                );
                log::trace!("[pw_scroll_into_view] completed successfully");
                ToolResult::ok(data)
            }
            Err(e) => {
                log::error!("[pw_scroll_into_view] error: {e:?}");
                ToolResult::err(e)
            }
        }
    }
}
