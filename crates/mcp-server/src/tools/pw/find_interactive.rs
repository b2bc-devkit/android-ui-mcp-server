use crate::tools::pw::helpers::lock_session;
use crate::tools::{McpTool, ToolResult};
use serde_json::{Value, json};

pub(super) struct FindInteractiveTool;

impl FindInteractiveTool {
    pub(super) fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for FindInteractiveTool {
    fn name(&self) -> &str {
        "pw_find_interactive"
    }

    fn description(&self) -> &str {
        "Find all interactive elements (buttons, links, inputs, etc.) in the WebView"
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
        log::trace!("[pw_find_interactive] called with args: {_args:?}");
        let result = match lock_session().await {
            Ok(mut guard) => {
                let session = guard.as_mut().expect("session guard checked");
                session.controller.find_interactive().await
            }
            Err(e) => {
                log::error!("[pw_find_interactive] error: {e:?}");
                return e;
            }
        };
        match result {
            Ok(elements) => {
                let mut data = serde_json::Map::new();
                data.insert("success".into(), json!(true));
                data.insert("elements".into(), elements);
                log::trace!("[pw_find_interactive] completed successfully");
                ToolResult::ok(data)
            }
            Err(e) => {
                log::error!("[pw_find_interactive] error: {e:?}");
                ToolResult::err(e)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::significant_drop_tightening,
        reason = "session_test_guard/TestSession are RAII guards held for the whole test"
    )]
    use super::*;
    use crate::webview::clear_session_for_test;
    use crate::webview::testkit::{CdpReply, TestSession, session_test_guard};
    use serde_json::json;

    #[test]
    fn exposes_find_interactive_definition() {
        let tool = FindInteractiveTool;
        assert_eq!(tool.name(), "pw_find_interactive");
        assert_ne!(tool.description(), "");
        assert_eq!(tool.input_schema()["required"], json!([]));
    }

    #[tokio::test]
    async fn errors_without_session() {
        let _guard = session_test_guard().await;
        clear_session_for_test().await;
        let result = FindInteractiveTool.execute(&json!({})).await;
        assert!(!result.success);
        assert!(result.error.unwrap().contains("Not connected"));
    }

    #[tokio::test]
    async fn succeeds() {
        let session = TestSession::with_rules(&[
            ("1.0.0-rust", CdpReply::eval_string("payload ok")),
            (
                "__mcpPW.findInteractive()",
                CdpReply::eval_value(json!([{"tag": "button"}])),
            ),
        ])
        .await;
        let result = FindInteractiveTool.execute(&json!({})).await;
        assert!(result.success, "unexpected error: {:?}", result.error);
        assert_eq!(result.data["elements"], json!([{"tag": "button"}]));
        session.disconnect().await;
    }

    #[tokio::test]
    async fn propagates_controller_error() {
        let session = TestSession::with_rules(&[
            ("1.0.0-rust", CdpReply::eval_string("payload ok")),
            (
                "__mcpPW.findInteractive()",
                CdpReply::Error("cdp boom".to_string()),
            ),
        ])
        .await;
        let result = FindInteractiveTool.execute(&json!({})).await;
        assert!(!result.success);
        assert!(result.error.unwrap().contains("cdp boom"));
        session.disconnect().await;
    }
}
