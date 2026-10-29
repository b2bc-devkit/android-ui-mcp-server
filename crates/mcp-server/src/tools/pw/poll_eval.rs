use crate::tools::pw::helpers::{lock_session, opt_number, require_str};
use crate::tools::{McpTool, ToolResult};
use serde_json::{Value, json};

pub(super) struct PollEvalTool;

impl PollEvalTool {
    pub(super) fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for PollEvalTool {
    fn name(&self) -> &str {
        "pw_poll_eval"
    }

    fn description(&self) -> &str {
        "Poll a JavaScript expression in the WebView until it returns a truthy value or times out"
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "expression": {
                    "type": "string",
                    "description": "JavaScript expression to poll"
                },
                "timeoutMs": {
                    "type": "number",
                    "description": "Maximum time to wait in milliseconds (default 5000)",
                    "default": 5000
                },
                "intervalMs": {
                    "type": "number",
                    "description": "Polling interval in milliseconds (default 500)",
                    "default": 500
                },
                "serial": {
                    "type": "string",
                    "description": "Device serial number (optional — uses default device if omitted)"
                }
            },
            "required": ["expression"]
        })
    }

    async fn execute(&self, args: &Value) -> ToolResult {
        log::trace!("[pw_poll_eval] called with args: {args:?}");
        let expression = match require_str(args, "expression") {
            Ok(v) => v,
            Err(e) => {
                log::error!("[pw_poll_eval] error: {e:?}");
                return e;
            }
        };
        let timeout_ms = opt_number(args, "timeoutMs", 5000);
        let interval_ms = opt_number(args, "intervalMs", 500);
        let result = match lock_session().await {
            Ok(mut guard) => {
                let session = guard.as_mut().expect("session guard checked");
                session
                    .controller
                    .poll_eval(expression, timeout_ms, interval_ms)
                    .await
            }
            Err(e) => {
                log::error!("[pw_poll_eval] error: {e:?}");
                return e;
            }
        };
        match result {
            Ok(value) => {
                let mut data = serde_json::Map::new();
                data.insert("success".into(), json!(true));
                data.insert("value".into(), value);
                log::trace!("[pw_poll_eval] completed successfully");
                ToolResult::ok(data)
            }
            Err(e) => {
                log::error!("[pw_poll_eval] error: {e:?}");
                ToolResult::err(e)
            }
        }
    }
}
