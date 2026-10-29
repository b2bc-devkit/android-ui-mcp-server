use crate::tools::pw::helpers::{lock_session, require_str};
use crate::tools::{McpTool, ToolResult};
use serde_json::{Value, json};

pub(super) struct SelectReactComponentTool;

impl SelectReactComponentTool {
    pub(super) fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for SelectReactComponentTool {
    fn name(&self) -> &str {
        "pw_select_react_component"
    }

    fn description(&self) -> &str {
        "Select a React component in the WebView by CSS selector and return its Fiber instance details"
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
        log::trace!("[pw_select_react_component] called with args: {args:?}");
        let selector = match require_str(args, "selector") {
            Ok(v) => v,
            Err(e) => {
                log::error!("[pw_select_react_component] error: {e:?}");
                return e;
            }
        };
        let result = match lock_session().await {
            Ok(mut guard) => {
                let session = guard.as_mut().expect("session guard checked");
                session.controller.select_react_component(selector).await
            }
            Err(e) => {
                log::error!("[pw_select_react_component] error: {e:?}");
                return e;
            }
        };
        match result {
            Ok(fiber) => {
                let mut data = serde_json::Map::new();
                data.insert("success".into(), json!(true));
                data.insert("fiber".into(), fiber);
                log::trace!("[pw_select_react_component] completed successfully");
                ToolResult::ok(data)
            }
            Err(e) => {
                log::error!("[pw_select_react_component] error: {e:?}");
                ToolResult::err(e)
            }
        }
    }
}
