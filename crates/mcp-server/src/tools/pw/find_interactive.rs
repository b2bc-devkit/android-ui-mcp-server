use crate::tools::pw::helpers::lock_session;
use crate::tools::{McpTool, ToolResult};
use serde_json::{Value, json};

pub(super) struct FindInteractiveTool;

impl FindInteractiveTool {
    pub(super) fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for FindInteractiveTool {
    fn name(&self) -> &str {
        "pw_find_interactive"
    }

    fn description(&self) -> &str {
        "Find all interactive elements (buttons, links, inputs, etc.) in the WebView"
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
        log::trace!("[pw_find_interactive] called with args: {_args:?}");
        let result = match lock_session().await {
            Ok(mut guard) => {
                let session = guard.as_mut().expect("session guard checked");
                session.controller.find_interactive().await
            }
            Err(e) => {
                log::error!("[pw_find_interactive] error: {e:?}");
                return e;
            }
        };
        match result {
            Ok(elements) => {
                let mut data = serde_json::Map::new();
                data.insert("success".into(), json!(true));
                data.insert("elements".into(), elements);
                log::trace!("[pw_find_interactive] completed successfully");
                ToolResult::ok(data)
            }
            Err(e) => {
                log::error!("[pw_find_interactive] error: {e:?}");
                ToolResult::err(e)
            }
        }
    }
}
