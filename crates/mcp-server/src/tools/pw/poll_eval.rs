use crate::tools::pw::helpers::{lock_session, opt_number, require_str};
use crate::tools::{McpTool, ToolResult};
use serde_json::{Value, json};

pub(super) struct PollEvalTool;

impl PollEvalTool {
    pub(super) fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for PollEvalTool {
    fn name(&self) -> &str {
        "pw_poll_eval"
    }

    fn description(&self) -> &str {
        "Poll a JavaScript expression in the WebView until it returns a truthy value or times out"
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "expression": {
                    "type": "string",
                    "description": "JavaScript expression to poll"
                },
                "timeoutMs": {
                    "type": "number",
                    "description": "Maximum time to wait in milliseconds (default 5000)",
                    "default": 5000
                },
                "intervalMs": {
                    "type": "number",
                    "description": "Polling interval in milliseconds (default 500)",
                    "default": 500
                },
                "serial": {
                    "type": "string",
                    "description": "Device serial number (optional — uses default device if omitted)"
                }
            },
            "required": ["expression"]
        })
    }

    async fn execute(&self, args: &Value) -> ToolResult {
        log::trace!("[pw_poll_eval] called with args: {args:?}");
        let expression = match require_str(args, "expression") {
            Ok(v) => v,
            Err(e) => {
                log::error!("[pw_poll_eval] error: {e:?}");
                return e;
            }
        };
        let timeout_ms = opt_number(args, "timeoutMs", 5000);
        let interval_ms = opt_number(args, "intervalMs", 500);
        let result = match lock_session().await {
            Ok(mut guard) => {
                let session = guard.as_mut().expect("session guard checked");
                session
                    .controller
                    .poll_eval(expression, timeout_ms, interval_ms)
                    .await
            }
            Err(e) => {
                log::error!("[pw_poll_eval] error: {e:?}");
                return e;
            }
        };
        match result {
            Ok(value) => {
                let mut data = serde_json::Map::new();
                data.insert("success".into(), json!(true));
                data.insert("value".into(), value);
                log::trace!("[pw_poll_eval] completed successfully");
                ToolResult::ok(data)
            }
            Err(e) => {
                log::error!("[pw_poll_eval] error: {e:?}");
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
    fn exposes_oll_eval_definition() {
        let tool = PollEvalTool;
        assert_eq!(tool.name(), "pw_poll_eval");
        assert_ne!(tool.description(), "");
        assert_eq!(tool.input_schema()["required"], json!(["expression"]));
    }

    #[tokio::test]
    async fn rejects_missing_or_invalid_args() {
        let r = PollEvalTool.execute(&json!({})).await;
        assert!(!r.success);
        assert_eq!(r.error.as_deref(), Some("expression is required"));
    }

    #[tokio::test]
    async fn errors_without_session() {
        let _guard = session_test_guard().await;
        clear_session_for_test().await;
        let result = PollEvalTool
            .execute(&json!({"expression": "window.ready", "timeoutMs": 5000, "intervalMs": 50}))
            .await;
        assert!(!result.success);
        assert!(result.error.unwrap().contains("Not connected"));
    }

    #[tokio::test]
    async fn succeeds() {
        let session =
            TestSession::with_rules(&[("window.ready", CdpReply::eval_value(json!("ready")))])
                .await;
        let result = PollEvalTool
            .execute(&json!({"expression": "window.ready", "timeoutMs": 5000, "intervalMs": 50}))
            .await;
        assert!(result.success, "unexpected error: {:?}", result.error);
        assert_eq!(result.data["value"], json!("ready"));
        session.disconnect().await;
    }

    #[tokio::test]
    async fn propagates_controller_error() {
        let session =
            TestSession::with_rules(&[("window.ready", CdpReply::Error("cdp boom".to_string()))])
                .await;
        let result = PollEvalTool
            .execute(&json!({"expression": "window.ready", "timeoutMs": 5000, "intervalMs": 50}))
            .await;
        assert!(!result.success);
        assert!(result.error.unwrap().contains("cdp boom"));
        session.disconnect().await;
    }
}
