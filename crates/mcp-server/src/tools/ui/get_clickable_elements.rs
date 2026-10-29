use crate::tools::{McpTool, ToolResult};
use crate::ui::UiAutomatorBridge;
use serde_json::{Value, json};

pub(super) struct GetClickableElementsTool;

impl GetClickableElementsTool {
    pub(super) fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for GetClickableElementsTool {
    fn name(&self) -> &str {
        "ui_get_clickable_elements"
    }

    fn description(&self) -> &str {
        "Return all clickable elements in the current UI hierarchy, each with bounds, text, class, and resource-id."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "serial": { "type": "string", "description": "Optional device serial to target when multiple Android devices are connected" }
            },
            "required": []
        })
    }

    async fn execute(&self, args: &Value) -> ToolResult {
        log::trace!("[ui_get_clickable_elements] called with args: {args:?}");
        let serial = args.get("serial").and_then(serde_json::Value::as_str);

        let bridge = match UiAutomatorBridge::new() {
            Ok(b) => b,
            Err(e) => {
                log::error!("[ui_get_clickable_elements] error: {e:?}");
                return ToolResult::err(e);
            }
        };

        match bridge.get_clickable_elements(serial) {
            Ok(nodes) => {
                let elements: Vec<Value> = nodes
                    .iter()
                    .map(|node| {
                        let bounds = node
                            .bounds()
                            .map(|(x1, y1, x2, y2)| json!([[x1, y1], [x2, y2]]))
                            .unwrap_or(json!(null));
                        let center = node
                            .center()
                            .map(|(x, y)| json!([x, y]))
                            .unwrap_or(json!(null));
                        json!({
                            "text": node.text().unwrap_or(""),
                            "class": node.class().unwrap_or(""),
                            "resourceId": node.resource_id().unwrap_or(""),
                            "bounds": bounds,
                            "center": center
                        })
                    })
                    .collect();

                let mut data = serde_json::Map::new();
                data.insert("success".into(), json!(true));
                data.insert("count".into(), json!(elements.len()));
                data.insert("elements".into(), json!(elements));
                if let Some(s) = serial {
                    data.insert("serial".into(), json!(s));
                }
                log::trace!("[ui_get_clickable_elements] completed successfully");
                ToolResult::ok(data)
            }
            Err(e) => {
                log::error!("[ui_get_clickable_elements] error: {e:?}");
                ToolResult::err(e)
            }
        }
    }
}
