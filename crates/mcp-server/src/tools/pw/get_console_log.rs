use crate::tools::pw::helpers::lock_session;
use crate::tools::{McpTool, ToolResult};
use serde_json::{Value, json};

pub(super) struct GetConsoleLogTool;

impl GetConsoleLogTool {
    pub(super) fn new() -> Self {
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
        log::trace!("[pw_get_console_log] called with args: {_args:?}");
        let result = match lock_session().await {
            Ok(mut guard) => {
                let session = guard.as_mut().expect("session guard checked");
                session.controller.get_console_log().await
            }
            Err(e) => {
                log::error!("[pw_get_console_log] error: {e:?}");
                return e;
            }
        };
        match result {
            Ok(logs) => {
                let count = logs.as_array().map_or(0, std::vec::Vec::len);
                let mut data = serde_json::Map::new();
                data.insert("success".into(), json!(true));
                data.insert("logs".into(), logs);
                data.insert("count".into(), json!(count));
                log::trace!("[pw_get_console_log] completed successfully");
                ToolResult::ok(data)
            }
            Err(e) => {
                log::error!("[pw_get_console_log] error: {e:?}");
                ToolResult::err(e)
            }
        }
    }
}
