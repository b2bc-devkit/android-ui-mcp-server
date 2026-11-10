use crate::tools::pw::helpers::{lock_session, require_str};
use crate::tools::{McpTool, ToolResult};
use serde_json::{Value, json};

pub(super) struct EvalTool;

impl EvalTool {
    pub(super) fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for EvalTool {
    fn name(&self) -> &str {
        "pw_eval"
    }

    fn description(&self) -> &str {
        "Evaluate a JavaScript expression in the WebView and return the result"
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "expression": {
                    "type": "string",
                    "description": "JavaScript expression to evaluate"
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
        log::trace!("[pw_eval] called with args: {args:?}");
        let expression = match require_str(args, "expression") {
            Ok(v) => v,
            Err(e) => {
                log::error!("[pw_eval] error: {e:?}");
                return e;
            }
        };
        let result = match lock_session().await {
            Ok(mut guard) => {
                let session = guard.as_mut().expect("session guard checked");
                session.controller.eval(expression).await
            }
            Err(e) => {
                log::error!("[pw_eval] error: {e:?}");
                return e;
            }
        };
        match result {
            Ok(result) => {
                let mut data = serde_json::Map::new();
                data.insert("success".into(), json!(true));
                data.insert("result".into(), result);
                log::trace!("[pw_eval] completed successfully");
                ToolResult::ok(data)
            }
            Err(e) => {
                log::error!("[pw_eval] error: {e:?}");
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
    fn exposes_eval_definition() {
        let tool = EvalTool;
        assert_eq!(tool.name(), "pw_eval");
        assert_ne!(tool.description(), "");
        assert_eq!(tool.input_schema()["required"], json!(["expression"]));
    }

    #[tokio::test]
    async fn rejects_missing_or_invalid_args() {
        let r = EvalTool.execute(&json!({})).await;
        assert!(!r.success);
        assert_eq!(r.error.as_deref(), Some("expression is required"));
    }

    #[tokio::test]
    async fn errors_without_session() {
        let _guard = session_test_guard().await;
        clear_session_for_test().await;
        let result = EvalTool
            .execute(&json!({"expression": "window.__pw_test"}))
            .await;
        assert!(!result.success);
        assert!(result.error.unwrap().contains("Not connected"));
    }

    #[tokio::test]
    async fn succeeds() {
        let session =
            TestSession::with_rules(&[("window.__pw_test", CdpReply::eval_value(json!(42)))]).await;
        let result = EvalTool
            .execute(&json!({"expression": "window.__pw_test"}))
            .await;
        assert!(result.success, "unexpected error: {:?}", result.error);
        assert_eq!(result.data["result"]["value"], json!(42));
        session.disconnect().await;
    }

    #[tokio::test]
    async fn propagates_controller_error() {
        let session = TestSession::with_rules(&[(
            "window.__pw_test",
            CdpReply::Error("cdp boom".to_string()),
        )])
        .await;
        let result = EvalTool
            .execute(&json!({"expression": "window.__pw_test"}))
            .await;
        assert!(!result.success);
        assert!(result.error.unwrap().contains("cdp boom"));
        session.disconnect().await;
    }
}
