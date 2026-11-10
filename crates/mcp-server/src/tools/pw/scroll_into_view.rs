use crate::tools::pw::helpers::{lock_session, require_str};
use crate::tools::{McpTool, ToolResult};
use serde_json::{Value, json};

pub(super) struct ScrollIntoViewTool;

impl ScrollIntoViewTool {
    pub(super) fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for ScrollIntoViewTool {
    fn name(&self) -> &str {
        "pw_scroll_into_view"
    }

    fn description(&self) -> &str {
        "Scroll an element into view in the WebView by CSS selector"
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "selector": {
                    "type": "string",
                    "description": "CSS selector of the element to scroll into view"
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
        log::trace!("[pw_scroll_into_view] called with args: {args:?}");
        let selector = match require_str(args, "selector") {
            Ok(v) => v,
            Err(e) => {
                log::error!("[pw_scroll_into_view] error: {e:?}");
                return e;
            }
        };
        let result = match lock_session().await {
            Ok(mut guard) => {
                let session = guard.as_mut().expect("session guard checked");
                session.controller.scroll_into_view(selector).await
            }
            Err(e) => {
                log::error!("[pw_scroll_into_view] error: {e:?}");
                return e;
            }
        };
        match result {
            Ok(()) => {
                let mut data = serde_json::Map::new();
                data.insert("success".into(), json!(true));
                data.insert(
                    "message".into(),
                    json!(format!("Scrolled '{selector}' into view")),
                );
                log::trace!("[pw_scroll_into_view] completed successfully");
                ToolResult::ok(data)
            }
            Err(e) => {
                log::error!("[pw_scroll_into_view] error: {e:?}");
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
    fn exposes_scroll_into_vie_definition() {
        let tool = ScrollIntoViewTool;
        assert_eq!(tool.name(), "pw_scroll_into_view");
        assert_ne!(tool.description(), "");
        assert_eq!(tool.input_schema()["required"], json!(["selector"]));
    }

    #[tokio::test]
    async fn rejects_missing_or_invalid_args() {
        let r = ScrollIntoViewTool.execute(&json!({})).await;
        assert!(!r.success);
        assert_eq!(r.error.as_deref(), Some("selector is required"));
    }

    #[tokio::test]
    async fn errors_without_session() {
        let _guard = session_test_guard().await;
        clear_session_for_test().await;
        let result = ScrollIntoViewTool.execute(&json!({"selector": "#s"})).await;
        assert!(!result.success);
        assert!(result.error.unwrap().contains("Not connected"));
    }

    #[tokio::test]
    async fn succeeds() {
        let session = TestSession::with_rules(&[
            ("1.0.0-rust", CdpReply::eval_string("payload ok")),
            ("__mcpPW.scrollIntoView(", CdpReply::eval_bool(true)),
        ])
        .await;
        let result = ScrollIntoViewTool.execute(&json!({"selector": "#s"})).await;
        assert!(result.success, "unexpected error: {:?}", result.error);
        assert_eq!(result.data["success"], json!(true));
        session.disconnect().await;
    }

    #[tokio::test]
    async fn propagates_controller_error() {
        let session = TestSession::with_rules(&[
            ("1.0.0-rust", CdpReply::eval_string("payload ok")),
            ("__mcpPW.scrollIntoView(", CdpReply::eval_bool(false)),
        ])
        .await;
        let result = ScrollIntoViewTool.execute(&json!({"selector": "#s"})).await;
        assert!(!result.success);
        assert!(result.error.unwrap().contains("Element not found"));
        session.disconnect().await;
    }
}
