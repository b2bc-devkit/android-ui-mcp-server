use crate::tools::{McpTool, ToolResult};
use crate::ui::UiAutomatorBridge;
use serde_json::{Value, json};

pub(super) struct SwipeTool;

impl SwipeTool {
    pub(super) fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for SwipeTool {
    fn name(&self) -> &str {
        "ui_swipe"
    }

    fn description(&self) -> &str {
        "Swipe from one coordinate to another over an optional duration (milliseconds)."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "x1": { "type": "number", "description": "Start x coordinate" },
                "y1": { "type": "number", "description": "Start y coordinate" },
                "x2": { "type": "number", "description": "End x coordinate" },
                "y2": { "type": "number", "description": "End y coordinate" },
                "durationMs": { "type": "number", "description": "Swipe duration in milliseconds (default 300)" },
                "serial": { "type": "string", "description": "Optional device serial to target when multiple Android devices are connected" }
            },
            "required": ["x1", "y1", "x2", "y2"]
        })
    }

    #[expect(
        clippy::as_conversions,
        clippy::cast_possible_truncation,
        reason = "f64->i32 coordinate casts are safe: values verified finite and within i32 range immediately above"
    )]
    async fn execute(&self, args: &Value) -> ToolResult {
        log::trace!("[ui_swipe] called with args: {args:?}");
        let x1 = args.get("x1").and_then(serde_json::Value::as_f64);
        let y1 = args.get("y1").and_then(serde_json::Value::as_f64);
        let x2 = args.get("x2").and_then(serde_json::Value::as_f64);
        let y2 = args.get("y2").and_then(serde_json::Value::as_f64);
        let duration_ms = u32::try_from(
            args.get("durationMs")
                .and_then(serde_json::Value::as_u64)
                .unwrap_or(300)
                .min(u64::from(u32::MAX)),
        )
        .unwrap_or(u32::MAX);
        let serial = args.get("serial").and_then(serde_json::Value::as_str);

        let (x1, y1, x2, y2) = if let (Some(a), Some(b), Some(c), Some(d)) = (x1, y1, x2, y2) {
            // Validate all coordinates are finite and within i32 range
            for (name, val) in [("x1", a), ("y1", b), ("x2", c), ("y2", d)] {
                if !val.is_finite() {
                    log::error!("[ui_swipe] {name} must be a finite number");
                    return ToolResult::err(format!("{name} must be a finite number"));
                }
                if val > f64::from(i32::MAX) || val < f64::from(i32::MIN) {
                    log::error!("[ui_swipe] {name} must be within i32 range");
                    return ToolResult::err(format!("{name} must be within i32 range"));
                }
            }
            (a as i32, b as i32, c as i32, d as i32)
        } else {
            log::error!("[ui_swipe] x1, y1, x2, y2 are required");
            return ToolResult::err("x1, y1, x2, y2 are required");
        };

        let bridge = match UiAutomatorBridge::new() {
            Ok(b) => b,
            Err(e) => {
                log::error!("[ui_swipe] error: {e:?}");
                return ToolResult::err(e);
            }
        };

        let result = bridge.swipe(serial, x1, y1, x2, y2, duration_ms);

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
            log::trace!("[ui_swipe] completed successfully");
            ToolResult::ok(data)
        } else {
            log::error!("[ui_swipe] command failed: {:?}", result.error);
            ToolResult {
                success: false,
                error: result.error,
                data,

                ..Default::default()
            }
        }
    }
}
