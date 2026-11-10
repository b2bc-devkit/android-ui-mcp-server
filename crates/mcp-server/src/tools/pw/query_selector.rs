use crate::tools::pw::helpers::{lock_session, require_str};
use crate::tools::{McpTool, ToolResult};
use serde_json::{Value, json};

pub(super) struct QuerySelectorTool;

impl QuerySelectorTool {
    pub(super) fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for QuerySelectorTool {
    fn name(&self) -> &str {
        "pw_query_selector"
    }

    fn description(&self) -> &str {
        "Query a single element in the WebView by CSS selector"
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "selector": {
                    "type": "string",
                    "description": "CSS selector to query"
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
        log::trace!("[pw_query_selector] called with args: {args:?}");
        let selector = match require_str(args, "selector") {
            Ok(v) => v,
            Err(e) => {
                log::error!("[pw_query_selector] error: {e:?}");
                return e;
            }
        };
        let result = match lock_session().await {
            Ok(mut guard) => {
                let session = guard.as_mut().expect("session guard checked");
                session.controller.query_selector(selector).await
            }
            Err(e) => {
                log::error!("[pw_query_selector] error: {e:?}");
                return e;
            }
        };
        match result {
            Ok(element) => {
                let mut data = serde_json::Map::new();
                data.insert("success".into(), json!(true));
                data.insert("element".into(), element);
                log::trace!("[pw_query_selector] completed successfully");
                ToolResult::ok(data)
            }
            Err(e) => {
                log::error!("[pw_query_selector] error: {e:?}");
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
    fn exposes_query_selector_definition() {
        let tool = QuerySelectorTool;
        assert_eq!(tool.name(), "pw_query_selector");
        assert_ne!(tool.description(), "");
        assert_eq!(tool.input_schema()["required"], json!(["selector"]));
    }

    #[tokio::test]
    async fn rejects_missing_or_invalid_args() {
        let r = QuerySelectorTool.execute(&json!({})).await;
        assert!(!r.success);
        assert_eq!(r.error.as_deref(), Some("selector is required"));
    }

    #[tokio::test]
    async fn errors_without_session() {
        let _guard = session_test_guard().await;
        clear_session_for_test().await;
        let result = QuerySelectorTool.execute(&json!({"selector": "#q"})).await;
        assert!(!result.success);
        assert!(result.error.unwrap().contains("Not connected"));
    }

    #[tokio::test]
    async fn succeeds() {
        let session = TestSession::with_rules(&[
            ("1.0.0-rust", CdpReply::eval_string("payload ok")),
            (
                "__mcpPW.querySelector(",
                CdpReply::eval_value(json!({"id": 1})),
            ),
        ])
        .await;
        let result = QuerySelectorTool.execute(&json!({"selector": "#q"})).await;
        assert!(result.success, "unexpected error: {:?}", result.error);
        assert_eq!(result.data["element"], json!({"id": 1}));
        session.disconnect().await;
    }

    #[tokio::test]
    async fn propagates_controller_error() {
        let session = TestSession::with_rules(&[
            ("1.0.0-rust", CdpReply::eval_string("payload ok")),
            (
                "__mcpPW.querySelector(",
                CdpReply::Error("cdp boom".to_string()),
            ),
        ])
        .await;
        let result = QuerySelectorTool.execute(&json!({"selector": "#q"})).await;
        assert!(!result.success);
        assert!(result.error.unwrap().contains("cdp boom"));
        session.disconnect().await;
    }
}
