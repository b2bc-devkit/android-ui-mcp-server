use crate::tools::pw::helpers::{lock_session, opt_str};
use crate::tools::{McpTool, ToolResult};
use serde_json::{json, Value};

pub struct DumpReactTreeTool;

impl DumpReactTreeTool {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for DumpReactTreeTool {
    fn name(&self) -> &str {
        "pw_dump_react_tree"
    }

    fn description(&self) -> &str {
        "Dump the full React component tree from the WebView, optionally starting from a root selector"
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "selector": {
                    "type": "string",
                    "description": "CSS selector of the root element (optional — defaults to document body)"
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
        let selector = opt_str(args, "selector");
        let mut guard = match lock_session().await {
            Ok(g) => g,
            Err(e) => return e,
        };
        let session = guard.as_mut().expect("session guard checked");
        match session.controller.dump_react_tree(selector).await {
            Ok(tree) => {
                let mut data = serde_json::Map::new();
                data.insert("success".into(), json!(true));
                data.insert("reactTree".into(), tree);
                ToolResult::ok(data)
            }
            Err(e) => ToolResult::err(e),
        }
    }
}
