use crate::tools::{McpTool, ToolResult};
use crate::ui::UiAutomatorBridge;
use crate::ui::xml_parser::find_by_xpath;
use serde_json::{Value, json};

pub(super) struct HighlightElementTool;

impl HighlightElementTool {
    pub(super) fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for HighlightElementTool {
    fn name(&self) -> &str {
        "ui_highlight_element"
    }

    fn description(&self) -> &str {
        "Find an element by XPath and return its screen bounds. The highlight overlay is not drawn (would require a custom overlay APK); bounds are returned for reference."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "xpath": { "type": "string", "description": "XPath-like selector of the element to highlight" },
                "serial": { "type": "string", "description": "Optional device serial to target when multiple Android devices are connected" }
            },
            "required": ["xpath"]
        })
    }

    async fn execute(&self, args: &Value) -> ToolResult {
        log::trace!("[ui_highlight_element] called with args: {args:?}");
        let xpath = args
            .get("xpath")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("");
        if xpath.is_empty() {
            log::error!("[ui_highlight_element] xpath is required");
            return ToolResult::err("xpath is required");
        }
        let serial = args.get("serial").and_then(serde_json::Value::as_str);

        let bridge = match UiAutomatorBridge::new() {
            Ok(b) => b,
            Err(e) => {
                log::error!("[ui_highlight_element] error: {e:?}");
                return ToolResult::err(e);
            }
        };

        let root = match bridge.dump_ui(serial) {
            Ok(r) => r,
            Err(e) => {
                log::error!("[ui_highlight_element] error: {e:?}");
                return ToolResult::err(e);
            }
        };

        let matches = find_by_xpath(&root, xpath);
        let Some(node) = matches.into_iter().next() else {
            log::error!("[ui_highlight_element] Element not found: {xpath}");
            return ToolResult::err(format!("Element not found: {xpath}"));
        };

        let Some((x1, y1, x2, y2)) = node.bounds() else {
            log::error!("[ui_highlight_element] Element found but has no bounds");
            return ToolResult::err("Element found but has no bounds");
        };

        // Best-effort highlight: draw a rectangle via the `screencap` + overlay approach is
        // not available without a custom app, so we just log the bounds. A future
        // implementation can push a transparent overlay APK.
        log::info!(
            "Highlight element bounds: [{x1},{y1}][{x2},{y2}] (overlay not implemented in Rust build)"
        );

        let mut data = serde_json::Map::new();
        data.insert("success".into(), json!(true));
        data.insert("bounds".into(), json!([[x1, y1], [x2, y2]]));
        data.insert("highlighted".into(), json!(false));
        data.insert(
            "note".into(),
            json!("Highlight overlay not implemented in Rust build; bounds returned for reference"),
        );
        if let Some(s) = serial {
            data.insert("serial".into(), json!(s));
        }
        log::trace!("[ui_highlight_element] completed successfully");
        ToolResult::ok(data)
    }
}
