use crate::tools::pw::helpers::lock_session;
use crate::tools::{McpTool, ToolResult};
use serde_json::{Value, json};

pub(super) struct ClearConsoleLogTool;

impl ClearConsoleLogTool {
    pub(super) fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for ClearConsoleLogTool {
    fn name(&self) -> &str {
        "pw_clear_console_log"
    }

    fn description(&self) -> &str {
        "Clear the collected console log entries in the WebView"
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
        log::trace!("[pw_clear_console_log] called with args: {_args:?}");
        let result = match lock_session().await {
            Ok(mut guard) => {
                let session = guard.as_mut().expect("session guard checked");
                session.controller.clear_console_log().await
            }
            Err(e) => {
                log::error!("[pw_clear_console_log] error: {e:?}");
                return e;
            }
        };
        match result {
            Ok(()) => {
                let mut data = serde_json::Map::new();
                data.insert("success".into(), json!(true));
                data.insert("message".into(), json!("Console log buffer cleared"));
                log::trace!("[pw_clear_console_log] completed successfully");
                ToolResult::ok(data)
            }
            Err(e) => {
                log::error!("[pw_clear_console_log] error: {e:?}");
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
    fn exposes_clear_console_log_definition() {
        let tool = ClearConsoleLogTool;
        assert_eq!(tool.name(), "pw_clear_console_log");
        assert_ne!(tool.description(), "");
        assert_eq!(tool.input_schema()["required"], json!([]));
    }

    #[tokio::test]
    async fn errors_without_session() {
        let _guard = session_test_guard().await;
        clear_session_for_test().await;
        let result = ClearConsoleLogTool.execute(&json!({})).await;
        assert!(!result.success);
        assert!(result.error.unwrap().contains("Not connected"));
    }

    #[tokio::test]
    async fn succeeds() {
        let session = TestSession::with_rules(&[
            ("1.0.0-rust", CdpReply::eval_string("payload ok")),
            ("__mcpPW.clearConsoleLogs()", CdpReply::eval_bool(true)),
        ])
        .await;
        let result = ClearConsoleLogTool.execute(&json!({})).await;
        assert!(result.success, "unexpected error: {:?}", result.error);
        assert_eq!(result.data["success"], json!(true));
        assert_eq!(result.data["message"], json!("Console log buffer cleared"));
        session.disconnect().await;
    }

    #[tokio::test]
    async fn propagates_controller_error() {
        let session = TestSession::with_rules(&[
            ("1.0.0-rust", CdpReply::eval_string("payload ok")),
            (
                "__mcpPW.clearConsoleLogs()",
                CdpReply::Error("cdp boom".to_string()),
            ),
        ])
        .await;
        let result = ClearConsoleLogTool.execute(&json!({})).await;
        assert!(!result.success);
        assert!(result.error.unwrap().contains("cdp boom"));
        session.disconnect().await;
    }
}
