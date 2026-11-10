use crate::tools::pw::helpers::{lock_session, opt_number, require_str};
use crate::tools::{McpTool, ToolResult};
use serde_json::{Value, json};

pub(super) struct WaitForTextChangeTool;

impl WaitForTextChangeTool {
    pub(super) fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for WaitForTextChangeTool {
    fn name(&self) -> &str {
        "pw_wait_for_text_change"
    }

    fn description(&self) -> &str {
        "Wait for the text content of an element to change from the original text"
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "selector": {
                    "type": "string",
                    "description": "CSS selector of the element to monitor"
                },
                "originalText": {
                    "type": "string",
                    "description": "The original text content to compare against"
                },
                "timeoutMs": {
                    "type": "number",
                    "description": "Maximum time to wait in milliseconds (default 5000)",
                    "default": 5000
                },
                "serial": {
                    "type": "string",
                    "description": "Device serial number (optional — uses default device if omitted)"
                }
            },
            "required": ["selector", "originalText"]
        })
    }

    async fn execute(&self, args: &Value) -> ToolResult {
        log::trace!("[pw_wait_for_text_change] called with args: {args:?}");
        let selector = match require_str(args, "selector") {
            Ok(v) => v,
            Err(e) => {
                log::error!("[pw_wait_for_text_change] error: {e:?}");
                return e;
            }
        };
        let original_text = match require_str(args, "originalText") {
            Ok(v) => v,
            Err(e) => {
                log::error!("[pw_wait_for_text_change] error: {e:?}");
                return e;
            }
        };
        let timeout_ms = opt_number(args, "timeoutMs", 5000);
        let result = match lock_session().await {
            Ok(mut guard) => {
                let session = guard.as_mut().expect("session guard checked");
                session
                    .controller
                    .wait_for_text_change(selector, original_text, timeout_ms)
                    .await
            }
            Err(e) => {
                log::error!("[pw_wait_for_text_change] error: {e:?}");
                return e;
            }
        };
        match result {
            Ok(new_text) => {
                let mut data = serde_json::Map::new();
                data.insert("success".into(), json!(true));
                data.insert("newText".into(), json!(new_text));
                log::trace!("[pw_wait_for_text_change] completed successfully");
                ToolResult::ok(data)
            }
            Err(e) => {
                log::error!("[pw_wait_for_text_change] error: {e:?}");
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
    fn exposes_ait_for_text_change_definition() {
        let tool = WaitForTextChangeTool;
        assert_eq!(tool.name(), "pw_wait_for_text_change");
        assert_ne!(tool.description(), "");
        assert_eq!(
            tool.input_schema()["required"],
            json!(["selector", "originalText"])
        );
    }

    #[tokio::test]
    async fn rejects_missing_or_invalid_args() {
        let r = WaitForTextChangeTool.execute(&json!({})).await;
        assert!(!r.success);
        assert_eq!(r.error.as_deref(), Some("selector is required"));
        let r = WaitForTextChangeTool
            .execute(&json!({"selector": "#t"}))
            .await;
        assert!(!r.success);
        assert_eq!(r.error.as_deref(), Some("originalText is required"));
    }

    #[tokio::test]
    async fn errors_without_session() {
        let _guard = session_test_guard().await;
        clear_session_for_test().await;
        let result = WaitForTextChangeTool
            .execute(&json!({"selector": "#t", "originalText": "old", "timeoutMs": 5000}))
            .await;
        assert!(!result.success);
        assert!(result.error.unwrap().contains("Not connected"));
    }

    #[tokio::test]
    async fn succeeds() {
        let session =
            TestSession::with_rules(&[("textContent", CdpReply::eval_string("new text"))]).await;
        let result = WaitForTextChangeTool
            .execute(&json!({"selector": "#t", "originalText": "old", "timeoutMs": 5000}))
            .await;
        assert!(result.success, "unexpected error: {:?}", result.error);
        assert_eq!(result.data["newText"], json!("new text"));
        session.disconnect().await;
    }

    #[tokio::test]
    async fn propagates_controller_error() {
        let session =
            TestSession::with_rules(&[("textContent", CdpReply::Error("cdp boom".to_string()))])
                .await;
        let result = WaitForTextChangeTool
            .execute(&json!({"selector": "#t", "originalText": "old", "timeoutMs": 5000}))
            .await;
        assert!(!result.success);
        assert!(result.error.unwrap().contains("cdp boom"));
        session.disconnect().await;
    }
}
