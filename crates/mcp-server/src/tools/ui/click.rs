use crate::tools::{McpTool, ToolResult};
use crate::ui::UiAutomatorBridge;
use serde_json::{Value, json};

pub(super) struct ClickTool;

impl ClickTool {
    pub(super) fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for ClickTool {
    fn name(&self) -> &str {
        "ui_click"
    }

    fn description(&self) -> &str {
        "Click an element by XPath selector or tap at absolute coordinates (x, y). Either `xpath` or both `x` and `y` must be provided."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "xpath": { "type": "string", "description": "XPath-like selector of the element to click" },
                "x": { "type": "number", "description": "Absolute x coordinate to tap" },
                "y": { "type": "number", "description": "Absolute y coordinate to tap" },
                "serial": { "type": "string", "description": "Optional device serial to target when multiple Android devices are connected" }
            },
            "required": []
        })
    }

    #[expect(
        clippy::as_conversions,
        clippy::cast_possible_truncation,
        reason = "f64->i32 coordinate cast is safe: values verified finite and within i32 range immediately above"
    )]
    async fn execute(&self, args: &Value) -> ToolResult {
        log::trace!("[ui_click] called with args: {args:?}");
        let serial = args.get("serial").and_then(serde_json::Value::as_str);
        let xpath = args.get("xpath").and_then(serde_json::Value::as_str);
        let x = args.get("x").and_then(serde_json::Value::as_f64);
        let y = args.get("y").and_then(serde_json::Value::as_f64);

        let bridge = match UiAutomatorBridge::new() {
            Ok(b) => b,
            Err(e) => {
                log::error!("[ui_click] error: {e:?}");
                return ToolResult::err(e);
            }
        };

        let result = if let Some(xpath) = xpath {
            bridge.click_by_xpath(serial, xpath)
        } else if let (Some(x), Some(y)) = (x, y) {
            // Validate coordinates are finite and within i32 range
            if !x.is_finite() || !y.is_finite() {
                log::error!("[ui_click] x and y must be finite numbers");
                return ToolResult::err("x and y must be finite numbers");
            }
            if x > f64::from(i32::MAX)
                || y > f64::from(i32::MAX)
                || x < f64::from(i32::MIN)
                || y < f64::from(i32::MIN)
            {
                log::error!("[ui_click] x and y must be within i32 range");
                return ToolResult::err("x and y must be within i32 range");
            }
            bridge.tap(serial, x as i32, y as i32)
        } else {
            log::error!("[ui_click] Either `xpath` or both `x` and `y` must be provided");
            return ToolResult::err("Either `xpath` or both `x` and `y` must be provided");
        };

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
            log::trace!("[ui_click] completed successfully");
            ToolResult::ok(data)
        } else {
            log::error!("[ui_click] command failed: {:?}", result.error);
            ToolResult {
                success: false,
                error: result.error,
                data,

                ..Default::default()
            }
        }
    }
}
