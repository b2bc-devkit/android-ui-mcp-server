use crate::tools::pw::helpers::{lock_session, opt_str};
use crate::tools::{McpTool, ToolResult};
use serde_json::{Value, json};

pub(super) struct DumpReactTreeTool;

impl DumpReactTreeTool {
    pub(super) fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for DumpReactTreeTool {
    fn name(&self) -> &str {
        "pw_dump_react_tree"
    }

    fn description(&self) -> &str {
        "Dump the full React component tree from the WebView, optionally starting from a root selector"
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "selector": {
                    "type": "string",
                    "description": "CSS selector of the root element (optional — defaults to document body)"
                },
                "serial": {
                    "type": "string",
                    "description": "Device serial number (optional — uses default device if omitted)"
                }
            },
            "required": []
        })
    }

    async fn execute(&self, args: &Value) -> ToolResult {
        log::trace!("[pw_dump_react_tree] called with args: {args:?}");
        let selector = opt_str(args, "selector");
        let result = match lock_session().await {
            Ok(mut guard) => {
                let session = guard.as_mut().expect("session guard checked");
                session.controller.dump_react_tree(selector).await
            }
            Err(e) => {
                log::error!("[pw_dump_react_tree] error: {e:?}");
                return e;
            }
        };
        match result {
            Ok(tree) => {
                let mut data = serde_json::Map::new();
                data.insert("success".into(), json!(true));
                data.insert("reactTree".into(), tree);
                log::trace!("[pw_dump_react_tree] completed successfully");
                ToolResult::ok(data)
            }
            Err(e) => {
                log::error!("[pw_dump_react_tree] error: {e:?}");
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
    fn exposes_dump_react_tree_definition() {
        let tool = DumpReactTreeTool;
        assert_eq!(tool.name(), "pw_dump_react_tree");
        assert_ne!(tool.description(), "");
        assert_eq!(tool.input_schema()["required"], json!([]));
    }

    #[tokio::test]
    async fn errors_without_session() {
        let _guard = session_test_guard().await;
        clear_session_for_test().await;
        let result = DumpReactTreeTool.execute(&json!({})).await;
        assert!(!result.success);
        assert!(result.error.unwrap().contains("Not connected"));
    }

    #[tokio::test]
    async fn succeeds() {
        let session = TestSession::with_rules(&[
            ("1.0.0-rust", CdpReply::eval_string("payload ok")),
            (
                "__mcpPW.dumpReactTree(",
                CdpReply::eval_value(json!({"tree": true})),
            ),
        ])
        .await;
        let result = DumpReactTreeTool.execute(&json!({})).await;
        assert!(result.success, "unexpected error: {:?}", result.error);
        let result = DumpReactTreeTool
            .execute(&json!({"selector": "#root"}))
            .await;
        assert!(result.success, "unexpected error: {:?}", result.error);
        assert_eq!(result.data["reactTree"], json!({"tree": true}));
        session.disconnect().await;
    }

    #[tokio::test]
    async fn propagates_controller_error() {
        let session = TestSession::with_rules(&[
            ("1.0.0-rust", CdpReply::eval_string("payload ok")),
            (
                "__mcpPW.dumpReactTree(",
                CdpReply::Error("cdp boom".to_string()),
            ),
        ])
        .await;
        let result = DumpReactTreeTool.execute(&json!({})).await;
        assert!(!result.success);
        assert!(result.error.unwrap().contains("cdp boom"));
        session.disconnect().await;
    }
}
