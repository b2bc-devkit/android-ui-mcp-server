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
        let mut guard = match lock_session().await {
            Ok(g) => g,
            Err(e) => return e,
        };
        let session = guard.as_mut().expect("session guard checked");
        match session.controller.clear_console_log().await {
            Ok(_) => {
                let mut data = serde_json::Map::new();
                data.insert("success".into(), json!(true));
                data.insert("message".into(), json!("Console log buffer cleared"));
                ToolResult::ok(data)
            }
            Err(e) => ToolResult::err(e),
        }
    }
}
