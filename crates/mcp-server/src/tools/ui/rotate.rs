use crate::tools::{McpTool, ToolResult};
use crate::ui::UiAutomatorBridge;
use serde_json::{json, Value};

pub struct RotateTool;

impl RotateTool {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for RotateTool {
    fn name(&self) -> &str {
        "ui_rotate"
    }

    fn description(&self) -> &str {
        "Rotate the device screen. Direction must be one of: portrait, landscape, reverse-portrait, reverse-landscape."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "direction": { "type": "string", "enum": ["portrait", "landscape", "reverse-portrait", "reverse-landscape"], "description": "Target rotation direction" },
                "serial": { "type": "string", "description": "Optional device serial to target when multiple Android devices are connected" }
            },
            "required": ["direction"]
        })
    }

    async fn execute(&self, args: &Value) -> ToolResult {
        let direction = args
            .get("direction")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("");
        if direction.is_empty() {
            return ToolResult::err("direction is required");
        }
        if !matches!(
            direction,
            "portrait" | "landscape" | "reverse-portrait" | "reverse-landscape"
        ) {
            return ToolResult::err(format!(
                "Invalid direction '{direction}'. Must be one of: portrait, landscape, reverse-portrait, reverse-landscape"
            ));
        }
        let serial = args.get("serial").and_then(serde_json::Value::as_str);

        let bridge = match UiAutomatorBridge::new() {
            Ok(b) => b,
            Err(e) => return ToolResult::err(e),
        };

        let result = bridge.rotate(serial, direction);

        let mut data = serde_json::Map::new();
        data.insert("success".into(), json!(result.success));
        if let Some(output) = &result.output {
            data.insert("output".into(), json!(output));
        }
        if let Some(error) = &result.error {
            if result.success {
                data.insert("warning".into(), json!(error));
            } else {
                data.insert("error".into(), json!(error));
            }
        }
        if let Some(s) = serial {
            data.insert("serial".into(), json!(s));
        }

        if result.success {
            ToolResult::ok(data)
        } else {
            ToolResult {
                success: false,
                error: result.error,
                data,
            }
        }
    }
}
