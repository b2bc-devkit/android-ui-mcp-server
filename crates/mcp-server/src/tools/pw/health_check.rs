use crate::tools::pw::helpers::lock_session;
use crate::tools::{McpTool, ToolResult};
use serde_json::{json, Value};

pub struct HealthCheckTool;

impl HealthCheckTool {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for HealthCheckTool {
    fn name(&self) -> &str {
        "pw_health_check"
    }

    fn description(&self) -> &str {
        "Check if the WebView is responsive and the page has finished loading"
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
        let mut guard = match lock_session().await {
            Ok(g) => g,
            Err(e) => return e,
        };
        let session = guard.as_mut().expect("session guard checked");
        match session.controller.health_check().await {
            Ok(healthy) => {
                let mut data = serde_json::Map::new();
                data.insert("success".into(), json!(true));
                data.insert("healthy".into(), json!(healthy));
                data.insert("connectedPackage".into(), json!(session.connected_package));
                ToolResult::ok(data)
            }
            Err(e) => ToolResult::err(e),
        }
    }
}
