use crate::tools::{McpTool, ToolResult};
use crate::ui::UiAutomatorBridge;
use serde_json::{Value, json};

pub(super) struct ScrollToTool;

impl ScrollToTool {
    pub(super) fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for ScrollToTool {
    fn name(&self) -> &str {
        "ui_scroll_to"
    }

    fn description(&self) -> &str {
        "Scroll (swipe up repeatedly) until an element matching the given XPath is found in the UI hierarchy."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "xpath": { "type": "string", "description": "XPath-like selector of the element to scroll to" },
                "serial": { "type": "string", "description": "Optional device serial to target when multiple Android devices are connected" }
            },
            "required": ["xpath"]
        })
    }

    async fn execute(&self, args: &Value) -> ToolResult {
        log::trace!("[ui_scroll_to] called with args: {args:?}");
        let xpath = args
            .get("xpath")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("");
        if xpath.is_empty() {
            log::error!("[ui_scroll_to] xpath is required");
            return ToolResult::err("xpath is required");
        }
        let serial = args.get("serial").and_then(serde_json::Value::as_str);

        let bridge = match UiAutomatorBridge::new() {
            Ok(b) => b,
            Err(e) => {
                log::error!("[ui_scroll_to] error: {e:?}");
                return ToolResult::err(e);
            }
        };

        // scroll_to blocks the current thread (swipe + sleep loop);
        // run it in a blocking task so we don't stall the async runtime.
        let bridge = std::sync::Arc::new(bridge);
        let xpath_owned = xpath.to_string();
        let serial_owned = serial.map(str::to_string);
        let result = tokio::task::spawn_blocking(move || {
            bridge.scroll_to(serial_owned.as_deref(), &xpath_owned)
        })
        .await
        .unwrap_or_else(|e| crate::adb::AdbResult::err(format!("spawn_blocking join error: {e}")));

        let mut data = serde_json::Map::new();
        data.insert("success".into(), json!(result.success));
        if let Some(output) = &result.output {
            data.insert("output".into(), json!(output));
        }
        if let Some(error) = &result.error {
            if result.success {
                data.insert("warning".into(), json!(error));
            } else {
                data.insert("error".into(), json!(error));
            }
        }
        if let Some(s) = serial {
            data.insert("serial".into(), json!(s));
        }

        if result.success {
            log::trace!("[ui_scroll_to] completed successfully");
            ToolResult::ok(data)
        } else {
            log::error!("[ui_scroll_to] command failed: {:?}", result.error);
            ToolResult {
                success: false,
                error: result.error,
                data,

                ..Default::default()
            }
        }
    }
}
