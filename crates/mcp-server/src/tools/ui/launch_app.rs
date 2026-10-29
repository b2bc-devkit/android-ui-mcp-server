use crate::tools::{McpTool, ToolResult};
use crate::ui::UiAutomatorBridge;
use serde_json::{Value, json};

pub(super) struct LaunchAppTool;

impl LaunchAppTool {
    pub(super) fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for LaunchAppTool {
    fn name(&self) -> &str {
        "ui_launch_app"
    }

    fn description(&self) -> &str {
        "Launch an app by package name (uses `monkey` with fallback to `am start`)."
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "package": { "type": "string", "description": "Package name of the app to launch (e.g. com.example.app)" },
                "serial": { "type": "string", "description": "Optional device serial to target when multiple Android devices are connected" }
            },
            "required": ["package"]
        })
    }

    async fn execute(&self, args: &Value) -> ToolResult {
        log::trace!("[ui_launch_app] called with args: {args:?}");
        let package = args
            .get("package")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("");
        if package.is_empty() {
            log::error!("[ui_launch_app] package is required");
            return ToolResult::err("package is required");
        }
        let serial = args.get("serial").and_then(serde_json::Value::as_str);

        let bridge = match UiAutomatorBridge::new() {
            Ok(b) => b,
            Err(e) => {
                log::error!("[ui_launch_app] error: {e:?}");
                return ToolResult::err(e);
            }
        };

        let result = bridge.launch_app(serial, package);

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
            log::trace!("[ui_launch_app] completed successfully");
            ToolResult::ok(data)
        } else {
            log::error!("[ui_launch_app] command failed: {:?}", result.error);
            ToolResult {
                success: false,
                error: result.error,
                data,

                ..Default::default()
            }
        }
    }
}
