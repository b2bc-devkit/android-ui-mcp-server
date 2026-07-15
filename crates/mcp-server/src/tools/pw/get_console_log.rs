use crate::tools::pw::helpers::lock_session;
use crate::tools::{McpTool, ToolResult};
use serde_json::{json, Value};

pub struct GetConsoleLogTool;

impl GetConsoleLogTool {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for GetConsoleLogTool {
    fn name(&self) -> &str {
        "pw_get_console_log"
    }

    fn description(&self) -> &str {
        "Get the collected console log entries from the WebView"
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
        match session.controller.get_console_log().await {
            Ok(logs) => {
                let count = logs.as_array().map_or(0, |a| a.len());
                let mut data = serde_json::Map::new();
                data.insert("success".into(), json!(true));
                data.insert("logs".into(), logs);
                data.insert("count".into(), json!(count));
                ToolResult::ok(data)
            }
            Err(e) => ToolResult::err(e),
        }
    }
}
