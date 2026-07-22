use crate::tools::pw::helpers::lock_session;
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
        log::trace!("[pw_scroll] called with args: {args:?}");
        // Use as_f64 directly (not opt_number) to support negative offsets.
        let x_f = args.get("x").and_then(Value::as_f64).unwrap_or(0.0);
        let y_f = args.get("y").and_then(Value::as_f64).unwrap_or(0.0);
        if !x_f.is_finite() || !y_f.is_finite() {
            log::error!("[pw_scroll] x and y must be finite numbers");
            return ToolResult::err("x and y must be finite numbers");
        }
        if x_f > i32::MAX as f64
            || x_f < i32::MIN as f64
            || y_f > i32::MAX as f64
            || y_f < i32::MIN as f64
        {
            log::error!("[pw_scroll] x and y must be within i32 range");
            return ToolResult::err("x and y must be within i32 range");
        }
        let x = x_f as i32;
        let y = y_f as i32;
        let result = match lock_session().await {
            Ok(mut guard) => {
                let session = guard.as_mut().expect("session guard checked");
                session.controller.scroll(x, y).await
            }
            Err(e) => {
                log::error!("[pw_scroll] error: {e:?}");
                return e;
            }
        };
        match result {
            Ok(()) => {
                let mut data = serde_json::Map::new();
                data.insert("success".into(), json!(true));
                data.insert("message".into(), json!(format!("Scrolled by ({x}, {y})")));
                log::trace!("[pw_scroll] completed successfully");
                ToolResult::ok(data)
            }
            Err(e) => {
                log::error!("[pw_scroll] error: {e:?}");
                ToolResult::err(e)
            }
        }
    }
}
