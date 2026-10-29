use crate::tools::pw::helpers::{lock_session, require_str};
use crate::tools::{McpTool, ToolResult};
use serde_json::{Value, json};

pub(super) struct EvalTool;

impl EvalTool {
    pub(super) fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for EvalTool {
    fn name(&self) -> &str {
        "pw_eval"
    }

    fn description(&self) -> &str {
        "Evaluate a JavaScript expression in the WebView and return the result"
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "expression": {
                    "type": "string",
                    "description": "JavaScript expression to evaluate"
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
        log::trace!("[pw_eval] called with args: {args:?}");
        let expression = match require_str(args, "expression") {
            Ok(v) => v,
            Err(e) => {
                log::error!("[pw_eval] error: {e:?}");
                return e;
            }
        };
        let result = match lock_session().await {
            Ok(mut guard) => {
                let session = guard.as_mut().expect("session guard checked");
                session.controller.eval(expression).await
            }
            Err(e) => {
                log::error!("[pw_eval] error: {e:?}");
                return e;
            }
        };
        match result {
            Ok(result) => {
                let mut data = serde_json::Map::new();
                data.insert("success".into(), json!(true));
                data.insert("result".into(), result);
                log::trace!("[pw_eval] completed successfully");
                ToolResult::ok(data)
            }
            Err(e) => {
                log::error!("[pw_eval] error: {e:?}");
                ToolResult::err(e)
            }
        }
    }
}
