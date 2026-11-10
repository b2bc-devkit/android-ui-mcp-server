use crate::tools::pw::helpers::{lock_session, require_str};
use crate::tools::{McpTool, ToolResult};
use serde_json::{Value, json};

pub(super) struct QuerySelectorAllTool;

impl QuerySelectorAllTool {
    pub(super) fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for QuerySelectorAllTool {
    fn name(&self) -> &str {
        "pw_query_selector_all"
    }

    fn description(&self) -> &str {
        "Query all matching elements in the WebView by CSS selector"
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
        log::trace!("[pw_query_selector_all] called with args: {args:?}");
        let selector = match require_str(args, "selector") {
            Ok(v) => v,
            Err(e) => {
                log::error!("[pw_query_selector_all] error: {e:?}");
                return e;
            }
        };
        let result = match lock_session().await {
            Ok(mut guard) => {
                let session = guard.as_mut().expect("session guard checked");
                session.controller.query_selector_all(selector).await
            }
            Err(e) => {
                log::error!("[pw_query_selector_all] error: {e:?}");
                return e;
            }
        };
        match result {
            Ok(elements) => {
                let count = elements.as_array().map_or(0, std::vec::Vec::len);
                let mut data = serde_json::Map::new();
                data.insert("success".into(), json!(true));
                data.insert("elements".into(), elements);
                data.insert("count".into(), json!(count));
                log::trace!("[pw_query_selector_all] completed successfully");
                ToolResult::ok(data)
            }
            Err(e) => {
                log::error!("[pw_query_selector_all] error: {e:?}");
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
    fn exposes_query_selector_all_definition() {
        let tool = QuerySelectorAllTool;
        assert_eq!(tool.name(), "pw_query_selector_all");
        assert_ne!(tool.description(), "");
        assert_eq!(tool.input_schema()["required"], json!(["selector"]));
    }

    #[tokio::test]
    async fn rejects_missing_or_invalid_args() {
        let r = QuerySelectorAllTool.execute(&json!({})).await;
        assert!(!r.success);
        assert_eq!(r.error.as_deref(), Some("selector is required"));
    }

    #[tokio::test]
    async fn errors_without_session() {
        let _guard = session_test_guard().await;
        clear_session_for_test().await;
        let result = QuerySelectorAllTool
            .execute(&json!({"selector": ".item"}))
            .await;
        assert!(!result.success);
        assert!(result.error.unwrap().contains("Not connected"));
    }

    #[tokio::test]
    async fn succeeds() {
        let session = TestSession::with_rules(&[
            ("1.0.0-rust", CdpReply::eval_string("payload ok")),
            (
                "__mcpPW.querySelectorAll(",
                CdpReply::eval_value(json!([{"id": 1}, {"id": 2}])),
            ),
        ])
        .await;
        let result = QuerySelectorAllTool
            .execute(&json!({"selector": ".item"}))
            .await;
        assert!(result.success, "unexpected error: {:?}", result.error);
        assert_eq!(result.data["count"], json!(2));
        session.disconnect().await;
    }

    #[tokio::test]
    async fn propagates_controller_error() {
        let session = TestSession::with_rules(&[
            ("1.0.0-rust", CdpReply::eval_string("payload ok")),
            (
                "__mcpPW.querySelectorAll(",
                CdpReply::Error("cdp boom".to_string()),
            ),
        ])
        .await;
        let result = QuerySelectorAllTool
            .execute(&json!({"selector": ".item"}))
            .await;
        assert!(!result.success);
        assert!(result.error.unwrap().contains("cdp boom"));
        session.disconnect().await;
    }
}
