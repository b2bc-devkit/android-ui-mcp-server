use crate::tools::{McpTool, ToolResult};
use serde_json::{json, Value};

pub struct RecordActionsTool;

impl RecordActionsTool {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for RecordActionsTool {
    fn name(&self) -> &str {
        "ui_record_actions"
    }

    fn description(&self) -> &str {
        "Start recording UI actions on the device. NOTE: Recording is a UI-side feature and is not implemented in the Rust backend; a placeholder is returned."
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
        let serial = args.get("serial").and_then(serde_json::Value::as_str);

        let mut data = serde_json::Map::new();
        data.insert("recording".into(), json!(false));
        data.insert(
            "message".into(),
            json!("Recording not implemented — this is a UI-side feature handled by the admin dashboard."),
        );
        if let Some(s) = serial {
            data.insert("serial".into(), json!(s));
        }
        ToolResult {
            success: false,
            error: Some("Recording is not implemented in the Rust backend".to_string()),
            data,
        }
    }
}
