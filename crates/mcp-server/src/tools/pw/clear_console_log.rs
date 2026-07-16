use crate::tools::pw::helpers::lock_session;
use crate::tools::{McpTool, ToolResult};
use serde_json::{json, Value};

pub struct ClearConsoleLogTool;

impl ClearConsoleLogTool {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for ClearConsoleLogTool {
    fn name(&self) -> &str {
        "pw_clear_console_log"
    }

    fn description(&self) -> &str {
        "Clear the collected console log entries in the WebView"
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "serial": {
                    "type": "string",
                    "description": "Device serial number (optional — uses default device if omitted)"
                }
            },
            "required": []
        })
    }

    async fn execute(&self, _args: &Value) -> ToolResult {
        let result = match lock_session().await {
            Ok(mut guard) => {
                let session = guard.as_mut().expect("session guard checked");
                session.controller.clear_console_log().await
            }
            Err(e) => return e,
        };
        match result {
            Ok(()) => {
                let mut data = serde_json::Map::new();
                data.insert("success".into(), json!(true));
                data.insert("message".into(), json!("Console log buffer cleared"));
                ToolResult::ok(data)
            }
            Err(e) => ToolResult::err(e),
        }
    }
}
