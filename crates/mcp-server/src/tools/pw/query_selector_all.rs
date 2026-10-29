use crate::tools::pw::helpers::{lock_session, require_str};
use crate::tools::{McpTool, ToolResult};
use serde_json::{Value, json};

pub(super) struct QuerySelectorAllTool;

impl QuerySelectorAllTool {
    pub(super) fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for QuerySelectorAllTool {
    fn name(&self) -> &str {
        "pw_query_selector_all"
    }

    fn description(&self) -> &str {
        "Query all matching elements in the WebView by CSS selector"
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "selector": {
                    "type": "string",
                    "description": "CSS selector to query"
                },
                "serial": {
                    "type": "string",
                    "description": "Device serial number (optional — uses default device if omitted)"
                }
            },
            "required": ["selector"]
        })
    }

    async fn execute(&self, args: &Value) -> ToolResult {
        log::trace!("[pw_query_selector_all] called with args: {args:?}");
        let selector = match require_str(args, "selector") {
            Ok(v) => v,
            Err(e) => {
                log::error!("[pw_query_selector_all] error: {e:?}");
                return e;
            }
        };
        let result = match lock_session().await {
            Ok(mut guard) => {
                let session = guard.as_mut().expect("session guard checked");
                session.controller.query_selector_all(selector).await
            }
            Err(e) => {
                log::error!("[pw_query_selector_all] error: {e:?}");
                return e;
            }
        };
        match result {
            Ok(elements) => {
                let count = elements.as_array().map_or(0, std::vec::Vec::len);
                let mut data = serde_json::Map::new();
                data.insert("success".into(), json!(true));
                data.insert("elements".into(), elements);
                data.insert("count".into(), json!(count));
                log::trace!("[pw_query_selector_all] completed successfully");
                ToolResult::ok(data)
            }
            Err(e) => {
                log::error!("[pw_query_selector_all] error: {e:?}");
                ToolResult::err(e)
            }
        }
    }
}
