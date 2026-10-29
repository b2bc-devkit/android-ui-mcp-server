use crate::tools::pw::helpers::{lock_session, opt_str};
use crate::tools::{McpTool, ToolResult};
use serde_json::{Value, json};

pub(super) struct DumpReactTreeTool;

impl DumpReactTreeTool {
    pub(super) fn new() -> Self {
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
        log::trace!("[pw_dump_react_tree] called with args: {args:?}");
        let selector = opt_str(args, "selector");
        let result = match lock_session().await {
            Ok(mut guard) => {
                let session = guard.as_mut().expect("session guard checked");
                session.controller.dump_react_tree(selector).await
            }
            Err(e) => {
                log::error!("[pw_dump_react_tree] error: {e:?}");
                return e;
            }
        };
        match result {
            Ok(tree) => {
                let mut data = serde_json::Map::new();
                data.insert("success".into(), json!(true));
                data.insert("reactTree".into(), tree);
                log::trace!("[pw_dump_react_tree] completed successfully");
                ToolResult::ok(data)
            }
            Err(e) => {
                log::error!("[pw_dump_react_tree] error: {e:?}");
                ToolResult::err(e)
            }
        }
    }
}
