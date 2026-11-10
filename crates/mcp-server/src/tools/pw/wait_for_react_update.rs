use crate::tools::pw::helpers::{lock_session, opt_number, require_str};
use crate::tools::{McpTool, ToolResult};
use serde_json::{Value, json};

pub(super) struct WaitForReactUpdateTool;

impl WaitForReactUpdateTool {
    pub(super) fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for WaitForReactUpdateTool {
    fn name(&self) -> &str {
        "pw_wait_for_react_update"
    }

    fn description(&self) -> &str {
        "Wait for a React component to update (re-render) in the WebView by monitoring its Fiber"
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "selector": {
                    "type": "string",
                    "description": "CSS selector of the element to monitor"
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
            "required": ["selector"]
        })
    }

    async fn execute(&self, args: &Value) -> ToolResult {
        log::trace!("[pw_wait_for_react_update] called with args: {args:?}");
        let selector = match require_str(args, "selector") {
            Ok(v) => v,
            Err(e) => {
                log::error!("[pw_wait_for_react_update] error: {e:?}");
                return e;
            }
        };
        let timeout_ms = opt_number(args, "timeoutMs", 5000);
        let result = match lock_session().await {
            Ok(mut guard) => {
                let session = guard.as_mut().expect("session guard checked");
                session
                    .controller
                    .wait_for_react_update(selector, timeout_ms)
                    .await
            }
            Err(e) => {
                log::error!("[pw_wait_for_react_update] error: {e:?}");
                return e;
            }
        };
        match result {
            Ok(()) => {
                let mut data = serde_json::Map::new();
                data.insert("success".into(), json!(true));
                data.insert(
                    "message".into(),
                    json!(format!(
                        "React component '{selector}' updated within {timeout_ms}ms"
                    )),
                );
                log::trace!("[pw_wait_for_react_update] completed successfully");
                ToolResult::ok(data)
            }
            Err(e) => {
                log::error!("[pw_wait_for_react_update] error: {e:?}");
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
    fn exposes_ait_for_react_update_definition() {
        let tool = WaitForReactUpdateTool;
        assert_eq!(tool.name(), "pw_wait_for_react_update");
        assert_ne!(tool.description(), "");
        assert_eq!(tool.input_schema()["required"], json!(["selector"]));
    }

    #[tokio::test]
    async fn rejects_missing_or_invalid_args() {
        let r = WaitForReactUpdateTool.execute(&json!({})).await;
        assert!(!r.success);
        assert_eq!(r.error.as_deref(), Some("selector is required"));
    }

    #[tokio::test]
    async fn errors_without_session() {
        let _guard = session_test_guard().await;
        clear_session_for_test().await;
        let result = WaitForReactUpdateTool
            .execute(&json!({"selector": "#el", "timeoutMs": 5000}))
            .await;
        assert!(!result.success);
        assert!(result.error.unwrap().contains("Not connected"));
    }

    #[tokio::test]
    async fn succeeds_when_counter_advances() {
        let session = TestSession::connect().await;
        // payload eval, initial counter, then an advanced counter.
        session.cdp.script(&[
            CdpReply::eval_string("payload ok"),
            CdpReply::eval_i64(1),
            CdpReply::eval_i64(2),
        ]);
        let result = WaitForReactUpdateTool
            .execute(&json!({"selector": "#el", "timeoutMs": 5000}))
            .await;
        assert!(result.success, "unexpected error: {:?}", result.error);
        session.disconnect().await;
    }

    #[tokio::test]
    async fn propagates_controller_error() {
        let session = TestSession::with_rules(&[
            ("1.0.0-rust", CdpReply::eval_string("payload ok")),
            (
                "getReactCommitCounter",
                CdpReply::Error("cdp boom".to_string()),
            ),
        ])
        .await;
        let result = WaitForReactUpdateTool
            .execute(&json!({"selector": "#el", "timeoutMs": 5000}))
            .await;
        assert!(!result.success);
        assert!(result.error.unwrap().contains("cdp boom"));
        session.disconnect().await;
    }
}
