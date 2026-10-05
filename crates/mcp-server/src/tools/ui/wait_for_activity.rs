use crate::tools::{McpTool, ToolResult};
use crate::ui::UiAutomatorBridge;
use serde_json::{Value, json};
use std::time::{Duration, Instant};

pub struct WaitForActivityTool;

impl WaitForActivityTool {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for WaitForActivityTool {
    fn name(&self) -> &str {
        "ui_wait_for_activity"
    }

    fn description(&self) -> &str {
        "Poll the current focused activity until it contains the given activity name, or the timeout expires."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "activity": { "type": "string", "description": "Activity name (or substring) to wait for" },
                "timeoutMs": { "type": "number", "description": "Timeout in milliseconds (default 10000)" },
                "serial": { "type": "string", "description": "Optional device serial to target when multiple Android devices are connected" }
            },
            "required": ["activity"]
        })
    }

    async fn execute(&self, args: &Value) -> ToolResult {
        log::trace!("[ui_wait_for_activity] called with args: {args:?}");
        let activity = args
            .get("activity")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("");
        if activity.is_empty() {
            log::error!("[ui_wait_for_activity] activity is required");
            return ToolResult::err("activity is required");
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
                log::error!("[ui_wait_for_activity] error: {e:?}");
                return ToolResult::err(e);
            }
        };

        // wait_for_activity blocks the current thread (ADB I/O + sleep loop);
        // run it in a blocking task so we don't stall the async runtime.
        let bridge = std::sync::Arc::new(bridge);
        let activity_owned = activity.to_string();
        let serial_owned = serial.map(str::to_string);
        let mut result = tokio::task::spawn_blocking(move || {
            wait_for_activity_blocking(
                &bridge,
                serial_owned.as_deref(),
                &activity_owned,
                timeout_ms,
            )
        })
        .await
        .unwrap_or_else(|e| {
            let mut data = serde_json::Map::new();
            data.insert("found".into(), json!(false));
            data.insert("activity".into(), json!(&activity));
            log::error!("[ui_wait_for_activity] command failed: {e:?}");
            ToolResult {
                success: false,
                error: Some(format!("spawn_blocking join error: {e}")),
                data,

                ..Default::default()
            }
        });

        // Re-insert serial into the result produced by the blocking task.
        if let Some(s) = serial {
            result.data.insert("serial".into(), json!(s));
        }
        result
    }
}

/// Blocking implementation of wait_for_activity — runs inside spawn_blocking.
fn wait_for_activity_blocking(
    bridge: &UiAutomatorBridge,
    serial: Option<&str>,
    activity: &str,
    timeout_ms: u64,
) -> ToolResult {
    let deadline = Instant::now() + Duration::from_millis(timeout_ms);
    let mut last_output: Option<String> = None;

    loop {
        let result = bridge.get_current_activity(serial);
        if result.success {
            if let Some(output) = &result.output {
                last_output = Some(output.clone());
                if output.contains(activity) {
                    let mut data = serde_json::Map::new();
                    data.insert("success".into(), json!(true));
                    data.insert("found".into(), json!(true));
                    data.insert("activity".into(), json!(activity));
                    data.insert("output".into(), json!(output));
                    log::trace!("[ui_wait_for_activity] completed successfully");
                    return ToolResult::ok(data);
                }
            }
        }

        if Instant::now() >= deadline {
            let mut data = serde_json::Map::new();
            data.insert("found".into(), json!(false));
            data.insert("activity".into(), json!(activity));
            if let Some(o) = last_output {
                data.insert("lastOutput".into(), json!(o));
            }
            return ToolResult {
                success: false,
                error: Some(format!(
                    "Activity '{activity}' not found within {timeout_ms}ms"
                )),
                data,

                ..Default::default()
            };
        }

        std::thread::sleep(Duration::from_millis(500));
    }
}
