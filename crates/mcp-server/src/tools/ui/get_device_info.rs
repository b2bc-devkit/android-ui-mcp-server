use crate::tools::{McpTool, ToolResult};
use crate::ui::UiAutomatorBridge;
use serde_json::{Value, json};

pub(super) struct GetDeviceInfoTool;

impl GetDeviceInfoTool {
    pub(super) fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for GetDeviceInfoTool {
    fn name(&self) -> &str {
        "ui_get_device_info"
    }

    fn description(&self) -> &str {
        "Get device info (model, brand, Android version, SDK, manufacturer) via `getprop`."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "serial": { "type": "string", "description": "Optional device serial to target when multiple Android devices are connected" }
            },
            "required": []
        })
    }

    async fn execute(&self, args: &Value) -> ToolResult {
        log::trace!("[ui_get_device_info] called with args: {args:?}");
        let serial = args.get("serial").and_then(serde_json::Value::as_str);

        let bridge = match UiAutomatorBridge::new() {
            Ok(b) => b,
            Err(e) => {
                log::error!("[ui_get_device_info] error: {e:?}");
                return ToolResult::err(e);
            }
        };

        let result = bridge.get_device_info(serial);

        let mut data = serde_json::Map::new();
        data.insert("success".into(), json!(result.success));
        if let Some(output) = &result.output {
            data.insert("rawOutput".into(), json!(output));
            // Parse "key=value" lines into a structured map.
            let mut info = serde_json::Map::new();
            for line in output.lines() {
                if let Some((key, value)) = line.split_once('=') {
                    info.insert(key.trim().to_string(), json!(value.trim()));
                }
            }
            data.insert("info".into(), json!(info));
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
            log::trace!("[ui_get_device_info] completed successfully");
            ToolResult::ok(data)
        } else {
            log::error!("[ui_get_device_info] command failed: {:?}", result.error);
            ToolResult {
                success: false,
                error: result.error,
                data,

                ..Default::default()
            }
        }
    }
}
