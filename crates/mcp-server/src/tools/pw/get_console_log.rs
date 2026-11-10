use crate::tools::pw::helpers::lock_session;
use crate::tools::{McpTool, ToolResult};
use serde_json::{Value, json};

pub(super) struct GetConsoleLogTool;

impl GetConsoleLogTool {
    pub(super) fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for GetConsoleLogTool {
    fn name(&self) -> &str {
        "pw_get_console_log"
    }

    fn description(&self) -> &str {
        "Get the collected console log entries from the WebView"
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
        log::trace!("[pw_get_console_log] called with args: {_args:?}");
        let result = match lock_session().await {
            Ok(mut guard) => {
                let session = guard.as_mut().expect("session guard checked");
                session.controller.get_console_log().await
            }
            Err(e) => {
                log::error!("[pw_get_console_log] error: {e:?}");
                return e;
            }
        };
        match result {
            Ok(logs) => {
                let count = logs.as_array().map_or(0, std::vec::Vec::len);
                let mut data = serde_json::Map::new();
                data.insert("success".into(), json!(true));
                data.insert("logs".into(), logs);
                data.insert("count".into(), json!(count));
                log::trace!("[pw_get_console_log] completed successfully");
                ToolResult::ok(data)
            }
            Err(e) => {
                log::error!("[pw_get_console_log] error: {e:?}");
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
    fn exposes_get_console_log_definition() {
        let tool = GetConsoleLogTool;
        assert_eq!(tool.name(), "pw_get_console_log");
        assert_ne!(tool.description(), "");
        assert_eq!(tool.input_schema()["required"], json!([]));
    }

    #[tokio::test]
    async fn errors_without_session() {
        let _guard = session_test_guard().await;
        clear_session_for_test().await;
        let result = GetConsoleLogTool.execute(&json!({})).await;
        assert!(!result.success);
        assert!(result.error.unwrap().contains("Not connected"));
    }

    #[tokio::test]
    async fn succeeds() {
        let session = TestSession::with_rules(&[
            ("1.0.0-rust", CdpReply::eval_string("payload ok")),
            (
                "__mcpPW.getConsoleLogs()",
                CdpReply::eval_value(json!([{"level": "log"}])),
            ),
        ])
        .await;
        let result = GetConsoleLogTool.execute(&json!({})).await;
        assert!(result.success, "unexpected error: {:?}", result.error);
        assert_eq!(result.data["count"], json!(1));
        assert_eq!(result.data["logs"], json!([{"level": "log"}]));
        session.disconnect().await;
    }

    #[tokio::test]
    async fn propagates_controller_error() {
        let session = TestSession::with_rules(&[
            ("1.0.0-rust", CdpReply::eval_string("payload ok")),
            (
                "__mcpPW.getConsoleLogs()",
                CdpReply::Error("cdp boom".to_string()),
            ),
        ])
        .await;
        let result = GetConsoleLogTool.execute(&json!({})).await;
        assert!(!result.success);
        assert!(result.error.unwrap().contains("cdp boom"));
        session.disconnect().await;
    }
}
