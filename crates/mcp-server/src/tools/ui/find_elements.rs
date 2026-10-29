use crate::tools::{McpTool, ToolResult};
use crate::ui::UiAutomatorBridge;
use crate::ui::xml_parser::find_by_xpath;
use serde_json::{Value, json};

pub(super) struct FindElementsTool;

impl FindElementsTool {
    pub(super) fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for FindElementsTool {
    fn name(&self) -> &str {
        "ui_find_elements"
    }

    fn description(&self) -> &str {
        "Find all elements matching an XPath-like selector in the current UI hierarchy. Returns an array of elements with bounds, text, class, and clickable flag."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "xpath": { "type": "string", "description": "XPath-like selector to match elements" },
                "serial": { "type": "string", "description": "Optional device serial to target when multiple Android devices are connected" }
            },
            "required": ["xpath"]
        })
    }

    async fn execute(&self, args: &Value) -> ToolResult {
        log::trace!("[ui_find_elements] called with args: {args:?}");
        let xpath = args
            .get("xpath")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("");
        if xpath.is_empty() {
            log::error!("[ui_find_elements] xpath is required");
            return ToolResult::err("xpath is required");
        }
        let serial = args.get("serial").and_then(serde_json::Value::as_str);

        let bridge = match UiAutomatorBridge::new() {
            Ok(b) => b,
            Err(e) => {
                log::error!("[ui_find_elements] error: {e:?}");
                return ToolResult::err(e);
            }
        };

        let root = match bridge.dump_ui(serial) {
            Ok(r) => r,
            Err(e) => {
                log::error!("[ui_find_elements] error: {e:?}");
                return ToolResult::err(e);
            }
        };

        let matches = find_by_xpath(&root, xpath);
        let elements: Vec<Value> = matches
            .iter()
            .map(|node| {
                let bounds = node
                    .bounds()
                    .map(|(x1, y1, x2, y2)| json!([[x1, y1], [x2, y2]]))
                    .unwrap_or(json!(null));
                json!({
                    "text": node.text().unwrap_or(""),
                    "class": node.class().unwrap_or(""),
                    "resourceId": node.resource_id().unwrap_or(""),
                    "clickable": node.is_clickable(),
                    "bounds": bounds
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
        log::trace!("[ui_find_elements] completed successfully");
        ToolResult::ok(data)
    }
}
