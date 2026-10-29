use crate::tools::{McpTool, ToolResult};
use serde_json::{Value, json};

pub(super) struct RecordActionsTool;

impl RecordActionsTool {
    pub(super) fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for RecordActionsTool {
    fn name(&self) -> &str {
        "ui_record_actions"
    }

    fn description(&self) -> &str {
        "Start recording UI actions on the device. Recording is a client-side feature handled by the admin dashboard (the MCP backend does not record — it returns success with recording=false)."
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
        log::trace!("[ui_record_actions] called with args: {args:?}");
        let serial = args.get("serial").and_then(serde_json::Value::as_str);

        let mut data = serde_json::Map::new();
        data.insert("recording".into(), json!(false));
        data.insert(
            "message".into(),
            json!("Recording is a client-side feature handled by the admin dashboard. The MCP backend does not record UI actions."),
        );
        if let Some(s) = serial {
            data.insert("serial".into(), json!(s));
        }
        log::trace!("[ui_record_actions] completed successfully");
        ToolResult {
            success: true,
            error: None,
            data,

            ..Default::default()
        }
    }
}
