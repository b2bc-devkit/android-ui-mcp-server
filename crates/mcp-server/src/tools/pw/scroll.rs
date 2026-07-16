use crate::tools::pw::helpers::{lock_session, opt_number};
use crate::tools::{McpTool, ToolResult};
use serde_json::{json, Value};

pub struct ScrollTool;

impl ScrollTool {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for ScrollTool {
    fn name(&self) -> &str {
        "pw_scroll"
    }

    fn description(&self) -> &str {
        "Scroll the WebView by relative x and y offsets"
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "x": {
                    "type": "number",
                    "description": "Horizontal scroll offset (default 0)",
                    "default": 0
                },
                "y": {
                    "type": "number",
                    "description": "Vertical scroll offset (default 0)",
                    "default": 0
                },
                "serial": {
                    "type": "string",
                    "description": "Device serial number (optional — uses default device if omitted)"
                }
            },
            "required": []
        })
    }

    async fn execute(&self, args: &Value) -> ToolResult {
        let x = opt_number(args, "x", 0) as i32;
        let y = opt_number(args, "y", 0) as i32;
        let result = match lock_session().await {
            Ok(mut guard) => {
                let session = guard.as_mut().expect("session guard checked");
                session.controller.scroll(x, y).await
            }
            Err(e) => return e,
        };
        match result {
            Ok(()) => {
                let mut data = serde_json::Map::new();
                data.insert("success".into(), json!(true));
                data.insert("message".into(), json!(format!("Scrolled by ({x}, {y})")));
                ToolResult::ok(data)
            }
            Err(e) => ToolResult::err(e),
        }
    }
}
