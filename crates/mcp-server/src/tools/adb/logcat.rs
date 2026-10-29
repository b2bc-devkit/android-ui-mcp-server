use crate::adb::AdbManager;
use crate::tools::{McpTool, ToolResult};
use serde_json::{Value, json};

pub(super) struct LogcatTool;

impl LogcatTool {
    pub(super) fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for LogcatTool {
    fn name(&self) -> &str {
        "adb_logcat"
    }

    fn description(&self) -> &str {
        "Retrieve recent logcat output from the connected Android device."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "filter": { "type": "string", "description": "Optional logcat filter spec (e.g. '*:E' or 'ActivityManager:I')" },
                "count": { "type": "number", "description": "Number of recent log lines to retrieve (default 100)" },
                "serial": { "type": "string", "description": "Optional device serial to target when multiple Android devices are connected" }
            },
            "required": []
        })
    }

    async fn execute(&self, args: &Value) -> ToolResult {
        log::trace!("[adb_logcat] called with args: {args:?}");
        let filter = args
            .get("filter")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("");
        let count = args
            .get("count")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(100);
        let serial = args.get("serial").and_then(serde_json::Value::as_str);

        // Validate filter — logcat filter specs contain alphanumeric, : . * _ - only.
        // This prevents command injection via the filter parameter.
        let command = if filter.is_empty() {
            format!("logcat -d -t {count}")
        } else {
            if !filter.chars().all(|c| {
                c.is_ascii_alphanumeric()
                    || c == ':'
                    || c == '.'
                    || c == '*'
                    || c == '_'
                    || c == '-'
                    || c == ' '
            }) {
                log::error!("[adb_logcat] Invalid filter: {filter}");
                return ToolResult::err(format!("Invalid filter: {filter}"));
            }
            format!("logcat -d -t {count} {filter}")
        };

        let manager = match AdbManager::new() {
            Ok(m) => m,
            Err(e) => {
                log::error!("[adb_logcat] error: {e:?}");
                return ToolResult::err(e);
            }
        };

        let result = manager.shell(serial, &command);

        let mut data = serde_json::Map::new();
        data.insert("success".into(), json!(result.success));
        if let Some(output) = &result.output {
            data.insert("output".into(), json!(output));
        }
        if let Some(s) = serial {
            data.insert("serial".into(), json!(s));
        }

        if result.success {
            log::trace!("[adb_logcat] completed successfully");
            ToolResult::ok(data)
        } else {
            log::error!("[adb_logcat] command failed: {:?}", result.error);
            ToolResult {
                success: false,
                error: result.error,
                data,

                ..Default::default()
            }
        }
    }
}
