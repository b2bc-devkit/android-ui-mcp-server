use crate::tools::pw::helpers::lock_session;
use crate::tools::{McpTool, ToolResult};
use serde_json::{Value, json};

pub(super) struct ClearConsoleLogTool;

impl ClearConsoleLogTool {
    pub(super) fn new() -> Self {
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
        log::trace!("[pw_clear_console_log] called with args: {_args:?}");
        let result = match lock_session().await {
            Ok(mut guard) => {
                let session = guard.as_mut().expect("session guard checked");
                session.controller.clear_console_log().await
            }
            Err(e) => {
                log::error!("[pw_clear_console_log] error: {e:?}");
                return e;
            }
        };
        match result {
            Ok(()) => {
                let mut data = serde_json::Map::new();
                data.insert("success".into(), json!(true));
                data.insert("message".into(), json!("Console log buffer cleared"));
                log::trace!("[pw_clear_console_log] completed successfully");
                ToolResult::ok(data)
            }
            Err(e) => {
                log::error!("[pw_clear_console_log] error: {e:?}");
                ToolResult::err(e)
            }
        }
    }
}
