use crate::tools::pw::helpers::{lock_session, require_str};
use crate::tools::{McpTool, ToolResult};
use serde_json::{Value, json};

pub(super) struct InjectScriptTool;

impl InjectScriptTool {
    pub(super) fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for InjectScriptTool {
    fn name(&self) -> &str {
        "pw_inject_script"
    }

    fn description(&self) -> &str {
        "Inject a JavaScript script into the WebView page"
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "script": {
                    "type": "string",
                    "description": "JavaScript code to inject into the page"
                },
                "serial": {
                    "type": "string",
                    "description": "Device serial number (optional — uses default device if omitted)"
                }
            },
            "required": ["script"]
        })
    }

    async fn execute(&self, args: &Value) -> ToolResult {
        log::trace!("[pw_inject_script] called with args: {args:?}");
        let script = match require_str(args, "script") {
            Ok(v) => v,
            Err(e) => {
                log::error!("[pw_inject_script] error: {e:?}");
                return e;
            }
        };
        let result = match lock_session().await {
            Ok(mut guard) => {
                let session = guard.as_mut().expect("session guard checked");
                session.controller.inject_script(script).await
            }
            Err(e) => {
                log::error!("[pw_inject_script] error: {e:?}");
                return e;
            }
        };
        match result {
            Ok(result) => {
                let mut data = serde_json::Map::new();
                data.insert("success".into(), json!(true));
                data.insert("result".into(), result);
                log::trace!("[pw_inject_script] completed successfully");
                ToolResult::ok(data)
            }
            Err(e) => {
                log::error!("[pw_inject_script] error: {e:?}");
                ToolResult::err(e)
            }
        }
    }
}
