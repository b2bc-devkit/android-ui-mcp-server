use crate::tools::pw::helpers::{lock_session, require_str};
use crate::tools::{McpTool, ToolResult};
use serde_json::{Value, json};

pub(super) struct ReactClickTool;

impl ReactClickTool {
    pub(super) fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for ReactClickTool {
    fn name(&self) -> &str {
        "pw_react_click"
    }

    fn description(&self) -> &str {
        "Click an element in the WebView using React's synthetic event system via Fiber"
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "selector": {
                    "type": "string",
                    "description": "CSS selector of the element to click"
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
        log::trace!("[pw_react_click] called with args: {args:?}");
        let selector = match require_str(args, "selector") {
            Ok(v) => v,
            Err(e) => {
                log::error!("[pw_react_click] error: {e:?}");
                return e;
            }
        };
        let result = match lock_session().await {
            Ok(mut guard) => {
                let session = guard.as_mut().expect("session guard checked");
                session.controller.react_click(selector).await
            }
            Err(e) => {
                log::error!("[pw_react_click] error: {e:?}");
                return e;
            }
        };
        match result {
            Ok(()) => {
                let mut data = serde_json::Map::new();
                data.insert("success".into(), json!(true));
                data.insert(
                    "message".into(),
                    json!(format!("React-clicked element: {selector}")),
                );
                log::trace!("[pw_react_click] completed successfully");
                ToolResult::ok(data)
            }
            Err(e) => {
                log::error!("[pw_react_click] error: {e:?}");
                ToolResult::err(e)
            }
        }
    }
}
