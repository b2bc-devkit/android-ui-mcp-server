use crate::tools::pw::helpers::{lock_session, opt_number, require_str};
use crate::tools::{McpTool, ToolResult};
use serde_json::{Value, json};

pub(super) struct WaitForReactUpdateTool;

impl WaitForReactUpdateTool {
    pub(super) fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for WaitForReactUpdateTool {
    fn name(&self) -> &str {
        "pw_wait_for_react_update"
    }

    fn description(&self) -> &str {
        "Wait for a React component to update (re-render) in the WebView by monitoring its Fiber"
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "selector": {
                    "type": "string",
                    "description": "CSS selector of the element to monitor"
                },
                "timeoutMs": {
                    "type": "number",
                    "description": "Maximum time to wait in milliseconds (default 5000)",
                    "default": 5000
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
        log::trace!("[pw_wait_for_react_update] called with args: {args:?}");
        let selector = match require_str(args, "selector") {
            Ok(v) => v,
            Err(e) => {
                log::error!("[pw_wait_for_react_update] error: {e:?}");
                return e;
            }
        };
        let timeout_ms = opt_number(args, "timeoutMs", 5000);
        let result = match lock_session().await {
            Ok(mut guard) => {
                let session = guard.as_mut().expect("session guard checked");
                session
                    .controller
                    .wait_for_react_update(selector, timeout_ms)
                    .await
            }
            Err(e) => {
                log::error!("[pw_wait_for_react_update] error: {e:?}");
                return e;
            }
        };
        match result {
            Ok(()) => {
                let mut data = serde_json::Map::new();
                data.insert("success".into(), json!(true));
                data.insert(
                    "message".into(),
                    json!(format!(
                        "React component '{selector}' updated within {timeout_ms}ms"
                    )),
                );
                log::trace!("[pw_wait_for_react_update] completed successfully");
                ToolResult::ok(data)
            }
            Err(e) => {
                log::error!("[pw_wait_for_react_update] error: {e:?}");
                ToolResult::err(e)
            }
        }
    }
}
