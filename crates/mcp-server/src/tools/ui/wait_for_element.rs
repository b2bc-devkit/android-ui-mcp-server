use crate::tools::{McpTool, ToolResult};
use crate::ui::UiAutomatorBridge;
use serde_json::{Value, json};

pub(super) struct WaitForElementTool;

impl WaitForElementTool {
    pub(super) fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for WaitForElementTool {
    fn name(&self) -> &str {
        "ui_wait_for_element"
    }

    fn description(&self) -> &str {
        "Poll the UI hierarchy until an element matching the given XPath appears, or the timeout expires."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "xpath": { "type": "string", "description": "XPath-like selector of the element to wait for" },
                "timeoutMs": { "type": "number", "description": "Timeout in milliseconds (default 10000)" },
                "serial": { "type": "string", "description": "Optional device serial to target when multiple Android devices are connected" }
            },
            "required": ["xpath"]
        })
    }

    async fn execute(&self, args: &Value) -> ToolResult {
        log::trace!("[ui_wait_for_element] called with args: {args:?}");
        let xpath = args
            .get("xpath")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("");
        if xpath.is_empty() {
            log::error!("[ui_wait_for_element] xpath is required");
            return ToolResult::err("xpath is required");
        }
        let timeout_ms = args
            .get("timeoutMs")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(10000)
            .min(300_000); // Cap at 5 minutes to prevent resource exhaustion
        let serial = args.get("serial").and_then(serde_json::Value::as_str);

        let bridge = match UiAutomatorBridge::new() {
            Ok(b) => b,
            Err(e) => {
                log::error!("[ui_wait_for_element] error: {e:?}");
                return ToolResult::err(e);
            }
        };

        // wait_for_element blocks the current thread; run it in a blocking task
        // so we don't stall the async runtime.
        let bridge_clone = std::sync::Arc::new(bridge);
        let xpath_owned = xpath.to_string();
        let serial_owned = serial.map(std::string::ToString::to_string);
        let result = tokio::task::spawn_blocking(move || {
            bridge_clone.wait_for_element(serial_owned.as_deref(), &xpath_owned, timeout_ms)
        })
        .await;

        match result {
            Ok(Ok(node)) => {
                let bounds = node
                    .bounds()
                    .map(|(x1, y1, x2, y2)| json!([[x1, y1], [x2, y2]]))
                    .unwrap_or(json!(null));
                let mut data = serde_json::Map::new();
                data.insert("success".into(), json!(true));
                data.insert("found".into(), json!(true));
                data.insert("text".into(), json!(node.text().unwrap_or("")));
                data.insert("class".into(), json!(node.class().unwrap_or("")));
                data.insert("bounds".into(), bounds);
                if let Some(s) = serial {
                    data.insert("serial".into(), json!(s));
                }
                log::trace!("[ui_wait_for_element] completed successfully");
                ToolResult::ok(data)
            }
            Ok(Err(e)) => {
                let mut data = serde_json::Map::new();
                data.insert("found".into(), json!(false));
                if let Some(s) = serial {
                    data.insert("serial".into(), json!(s));
                }
                log::error!("[ui_wait_for_element] command failed: {e:?}");
                ToolResult {
                    success: false,
                    error: Some(e),
                    data,

                    ..Default::default()
                }
            }
            Err(e) => ToolResult::err(format!("Wait task failed: {e}")),
        }
    }
}
