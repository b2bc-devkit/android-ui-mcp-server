use crate::tools::pw::helpers::{lock_session, require_str};
use crate::tools::{McpTool, ToolResult};
use serde_json::{Value, json};

pub(super) struct ReactSetInputTool;

impl ReactSetInputTool {
    pub(super) fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for ReactSetInputTool {
    fn name(&self) -> &str {
        "pw_react_set_input"
    }

    fn description(&self) -> &str {
        "Set the value of a React-controlled input in the WebView, triggering React state updates via Fiber"
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "selector": {
                    "type": "string",
                    "description": "CSS selector of the input element"
                },
                "value": {
                    "type": "string",
                    "description": "Value to set"
                },
                "serial": {
                    "type": "string",
                    "description": "Device serial number (optional — uses default device if omitted)"
                }
            },
            "required": ["selector", "value"]
        })
    }

    async fn execute(&self, args: &Value) -> ToolResult {
        log::trace!("[pw_react_set_input] called with args: {args:?}");
        let selector = match require_str(args, "selector") {
            Ok(v) => v,
            Err(e) => {
                log::error!("[pw_react_set_input] error: {e:?}");
                return e;
            }
        };
        let value = match require_str(args, "value") {
            Ok(v) => v,
            Err(e) => {
                log::error!("[pw_react_set_input] error: {e:?}");
                return e;
            }
        };
        let result = match lock_session().await {
            Ok(mut guard) => {
                let session = guard.as_mut().expect("session guard checked");
                session.controller.react_set_input(selector, value).await
            }
            Err(e) => {
                log::error!("[pw_react_set_input] error: {e:?}");
                return e;
            }
        };
        match result {
            Ok(()) => {
                let mut data = serde_json::Map::new();
                data.insert("success".into(), json!(true));
                data.insert(
                    "message".into(),
                    json!(format!("React-set value '{value}' on '{selector}'")),
                );
                log::trace!("[pw_react_set_input] completed successfully");
                ToolResult::ok(data)
            }
            Err(e) => {
                log::error!("[pw_react_set_input] error: {e:?}");
                ToolResult::err(e)
            }
        }
    }
}
