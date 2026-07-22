use crate::tools::{McpTool, ToolResult};
use crate::ui::UiAutomatorBridge;
use serde_json::{json, Value};

pub struct GetUiTreeTool;

impl GetUiTreeTool {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for GetUiTreeTool {
    fn name(&self) -> &str {
        "ui_get_ui_tree"
    }

    fn description(&self) -> &str {
        "Dump the current UI hierarchy (UiAutomator2 XML) and return it as a JSON tree of nodes."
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
        log::trace!("[ui_get_ui_tree] called with args: {args:?}");
        let serial = args.get("serial").and_then(serde_json::Value::as_str);

        let bridge = match UiAutomatorBridge::new() {
            Ok(b) => b,
            Err(e) => {
                log::error!("[ui_get_ui_tree] error: {e:?}");
                return ToolResult::err(e);
            }
        };

        match bridge.get_ui_tree(serial) {
            Ok(root) => {
                let mut data = serde_json::Map::new();
                data.insert("success".into(), json!(true));
                data.insert(
                    "tree".into(),
                    serde_json::to_value(&root).unwrap_or(json!(null)),
                );
                if let Some(s) = serial {
                    data.insert("serial".into(), json!(s));
                }
                log::trace!("[ui_get_ui_tree] completed successfully");
                ToolResult::ok(data)
            }
            Err(e) => {
                log::error!("[ui_get_ui_tree] error: {e:?}");
                ToolResult::err(e)
            }
        }
    }
}
