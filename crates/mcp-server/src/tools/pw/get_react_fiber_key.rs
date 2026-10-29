use crate::tools::pw::helpers::{lock_session, require_str};
use crate::tools::{McpTool, ToolResult};
use serde_json::{Value, json};

pub(super) struct GetReactFiberKeyTool;

impl GetReactFiberKeyTool {
    pub(super) fn new() -> Self {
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

    async fn execute(&self, args: &Value) -> ToolResult {
        log::trace!("[pw_get_react_fiber_key] called with args: {args:?}");
        let selector = match require_str(args, "selector") {
            Ok(v) => v,
            Err(e) => {
                log::error!("[pw_get_react_fiber_key] error: {e:?}");
                return e;
            }
        };
        let result = match lock_session().await {
            Ok(mut guard) => {
                let session = guard.as_mut().expect("session guard checked");
                session.controller.get_react_fiber_key(selector).await
            }
            Err(e) => {
                log::error!("[pw_get_react_fiber_key] error: {e:?}");
                return e;
            }
        };
        match result {
            Ok(key) => {
                let mut data = serde_json::Map::new();
                data.insert("success".into(), json!(true));
                data.insert("fiberKey".into(), json!(key));
                log::trace!("[pw_get_react_fiber_key] completed successfully");
                ToolResult::ok(data)
            }
            Err(e) => {
                log::error!("[pw_get_react_fiber_key] error: {e:?}");
                ToolResult::err(e)
            }
        }
    }
}
