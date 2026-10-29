use crate::tools::pw::helpers::lock_session;
use crate::tools::{McpTool, ToolResult};
use serde_json::{Value, json};

pub(super) struct GetPageInfoTool;

impl GetPageInfoTool {
    pub(super) fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for GetPageInfoTool {
    fn name(&self) -> &str {
        "pw_get_page_info"
    }

    fn description(&self) -> &str {
        "Get information about the current WebView page (URL, title, readyState)"
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "serial": {
                    "type": "string",
                    "description": "Device serial number (optional — uses default device if omitted)"
                }
            },
            "required": []
        })
    }

    async fn execute(&self, _args: &Value) -> ToolResult {
        log::trace!("[pw_get_page_info] called with args: {_args:?}");
        let result = match lock_session().await {
            Ok(mut guard) => {
                let session = guard.as_mut().expect("session guard checked");
                session.controller.get_page_info().await
            }
            Err(e) => {
                log::error!("[pw_get_page_info] error: {e:?}");
                return e;
            }
        };
        match result {
            Ok(info) => {
                let mut data = serde_json::Map::new();
                data.insert("success".into(), json!(true));
                data.insert("pageInfo".into(), info);
                log::trace!("[pw_get_page_info] completed successfully");
                ToolResult::ok(data)
            }
            Err(e) => {
                log::error!("[pw_get_page_info] error: {e:?}");
                ToolResult::err(e)
            }
        }
    }
}
