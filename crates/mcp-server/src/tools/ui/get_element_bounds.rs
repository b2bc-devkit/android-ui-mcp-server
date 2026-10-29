use crate::tools::{McpTool, ToolResult};
use crate::ui::UiAutomatorBridge;
use crate::ui::xml_parser::find_by_xpath;
use serde_json::{Value, json};

pub(super) struct GetElementBoundsTool;

impl GetElementBoundsTool {
    pub(super) fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for GetElementBoundsTool {
    fn name(&self) -> &str {
        "ui_get_element_bounds"
    }

    fn description(&self) -> &str {
        "Find an element by XPath and return its bounds [[x1,y1],[x2,y2]] and center coordinates."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "xpath": { "type": "string", "description": "XPath-like selector of the element" },
                "serial": { "type": "string", "description": "Optional device serial to target when multiple Android devices are connected" }
            },
            "required": ["xpath"]
        })
    }

    async fn execute(&self, args: &Value) -> ToolResult {
        log::trace!("[ui_get_element_bounds] called with args: {args:?}");
        let xpath = args
            .get("xpath")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("");
        if xpath.is_empty() {
            log::error!("[ui_get_element_bounds] xpath is required");
            return ToolResult::err("xpath is required");
        }
        let serial = args.get("serial").and_then(serde_json::Value::as_str);

        let bridge = match UiAutomatorBridge::new() {
            Ok(b) => b,
            Err(e) => {
                log::error!("[ui_get_element_bounds] error: {e:?}");
                return ToolResult::err(e);
            }
        };

        let root = match bridge.dump_ui(serial) {
            Ok(r) => r,
            Err(e) => {
                log::error!("[ui_get_element_bounds] error: {e:?}");
                return ToolResult::err(e);
            }
        };

        let matches = find_by_xpath(&root, xpath);
        let Some(node) = matches.into_iter().next() else {
            log::error!("[ui_get_element_bounds] Element not found: {xpath}");
            return ToolResult::err(format!("Element not found: {xpath}"));
        };

        let Some((x1, y1, x2, y2)) = node.bounds() else {
            log::error!("[ui_get_element_bounds] Element found but has no bounds");
            return ToolResult::err("Element found but has no bounds");
        };
        let (cx, cy) = (x1.saturating_add(x2) / 2, y1.saturating_add(y2) / 2);

        let mut data = serde_json::Map::new();
        data.insert("success".into(), json!(true));
        data.insert("bounds".into(), json!([[x1, y1], [x2, y2]]));
        data.insert("center".into(), json!([cx, cy]));
        data.insert("text".into(), json!(node.text().unwrap_or("")));
        data.insert("class".into(), json!(node.class().unwrap_or("")));
        if let Some(s) = serial {
            data.insert("serial".into(), json!(s));
        }
        log::trace!("[ui_get_element_bounds] completed successfully");
        ToolResult::ok(data)
    }
}
