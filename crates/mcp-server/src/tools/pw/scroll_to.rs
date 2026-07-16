use crate::tools::pw::helpers::lock_session;
use crate::tools::{McpTool, ToolResult};
use serde_json::{json, Value};

pub struct ScrollToTool;

impl ScrollToTool {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for ScrollToTool {
    fn name(&self) -> &str {
        "pw_scroll_to"
    }

    fn description(&self) -> &str {
        "Scroll the WebView to an absolute x and y position"
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "x": {
                    "type": "number",
                    "description": "Absolute horizontal scroll position"
                },
                "y": {
                    "type": "number",
                    "description": "Absolute vertical scroll position"
                },
                "serial": {
                    "type": "string",
                    "description": "Device serial number (optional — uses default device if omitted)"
                }
            },
            "required": ["x", "y"]
        })
    }

    async fn execute(&self, args: &Value) -> ToolResult {
        let x = match args.get("x").and_then(serde_json::Value::as_f64) {
            Some(v) => v as i32,
            None => return ToolResult::err("x is required"),
        };
        let y = match args.get("y").and_then(serde_json::Value::as_f64) {
            Some(v) => v as i32,
            None => return ToolResult::err("y is required"),
        };
        let result = match lock_session().await {
            Ok(mut guard) => {
                let session = guard.as_mut().expect("session guard checked");
                session.controller.scroll_to(x, y).await
            }
            Err(e) => return e,
        };
        match result {
            Ok(()) => {
                let mut data = serde_json::Map::new();
                data.insert("success".into(), json!(true));
                data.insert("message".into(), json!(format!("Scrolled to ({x}, {y})")));
                ToolResult::ok(data)
            }
            Err(e) => ToolResult::err(e),
        }
    }
}
