use crate::tools::pw::helpers::{lock_session, require_str};
use crate::tools::{McpTool, ToolResult};
use serde_json::{Value, json};

pub(super) struct PressTool;

impl PressTool {
    pub(super) fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for PressTool {
    fn name(&self) -> &str {
        "pw_press"
    }

    fn description(&self) -> &str {
        "Press a keyboard key in the WebView (dispatches keydown + keyup events)"
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "key": {
                    "type": "string",
                    "description": "Key to press (e.g. 'Enter', 'Escape', 'Tab')"
                },
                "serial": {
                    "type": "string",
                    "description": "Device serial number (optional — uses default device if omitted)"
                }
            },
            "required": ["key"]
        })
    }

    async fn execute(&self, args: &Value) -> ToolResult {
        log::trace!("[pw_press] called with args: {args:?}");
        let key = match require_str(args, "key") {
            Ok(v) => v,
            Err(e) => {
                log::error!("[pw_press] error: {e:?}");
                return e;
            }
        };
        let result = match lock_session().await {
            Ok(mut guard) => {
                let session = guard.as_mut().expect("session guard checked");
                session.controller.press(key).await
            }
            Err(e) => {
                log::error!("[pw_press] error: {e:?}");
                return e;
            }
        };
        match result {
            Ok(()) => {
                let mut data = serde_json::Map::new();
                data.insert("success".into(), json!(true));
                data.insert("message".into(), json!(format!("Pressed key: {key}")));
                log::trace!("[pw_press] completed successfully");
                ToolResult::ok(data)
            }
            Err(e) => {
                log::error!("[pw_press] error: {e:?}");
                ToolResult::err(e)
            }
        }
    }
}
