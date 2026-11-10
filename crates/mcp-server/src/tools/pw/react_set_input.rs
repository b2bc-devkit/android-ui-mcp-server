use crate::tools::pw::helpers::{lock_session, require_str};
use crate::tools::{McpTool, ToolResult};
use serde_json::{Value, json};

pub(super) struct ReactSetInputTool;

impl ReactSetInputTool {
    pub(super) fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for ReactSetInputTool {
    fn name(&self) -> &str {
        "pw_react_set_input"
    }

    fn description(&self) -> &str {
        "Set the value of a React-controlled input in the WebView, triggering React state updates via Fiber"
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "selector": {
                    "type": "string",
                    "description": "CSS selector of the input element"
                },
                "value": {
                    "type": "string",
                    "description": "Value to set"
                },
                "serial": {
                    "type": "string",
                    "description": "Device serial number (optional — uses default device if omitted)"
                }
            },
            "required": ["selector", "value"]
        })
    }

    async fn execute(&self, args: &Value) -> ToolResult {
        log::trace!("[pw_react_set_input] called with args: {args:?}");
        let selector = match require_str(args, "selector") {
            Ok(v) => v,
            Err(e) => {
                log::error!("[pw_react_set_input] error: {e:?}");
                return e;
            }
        };
        let value = match require_str(args, "value") {
            Ok(v) => v,
            Err(e) => {
                log::error!("[pw_react_set_input] error: {e:?}");
                return e;
            }
        };
        let result = match lock_session().await {
            Ok(mut guard) => {
                let session = guard.as_mut().expect("session guard checked");
                session.controller.react_set_input(selector, value).await
            }
            Err(e) => {
                log::error!("[pw_react_set_input] error: {e:?}");
                return e;
            }
        };
        match result {
            Ok(()) => {
                let mut data = serde_json::Map::new();
                data.insert("success".into(), json!(true));
                data.insert(
                    "message".into(),
                    json!(format!("React-set value '{value}' on '{selector}'")),
                );
                log::trace!("[pw_react_set_input] completed successfully");
                ToolResult::ok(data)
            }
            Err(e) => {
                log::error!("[pw_react_set_input] error: {e:?}");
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
    fn exposes_react_set_input_definition() {
        let tool = ReactSetInputTool;
        assert_eq!(tool.name(), "pw_react_set_input");
        assert_ne!(tool.description(), "");
        assert_eq!(
            tool.input_schema()["required"],
            json!(["selector", "value"])
        );
    }

    #[tokio::test]
    async fn rejects_missing_or_invalid_args() {
        let r = ReactSetInputTool.execute(&json!({})).await;
        assert!(!r.success);
        assert_eq!(r.error.as_deref(), Some("selector is required"));
        let r = ReactSetInputTool.execute(&json!({"selector": "#i"})).await;
        assert!(!r.success);
        assert_eq!(r.error.as_deref(), Some("value is required"));
    }

    #[tokio::test]
    async fn errors_without_session() {
        let _guard = session_test_guard().await;
        clear_session_for_test().await;
        let result = ReactSetInputTool
            .execute(&json!({"selector": "#in", "value": "v"}))
            .await;
        assert!(!result.success);
        assert!(result.error.unwrap().contains("Not connected"));
    }

    #[tokio::test]
    async fn succeeds() {
        let session = TestSession::with_rules(&[
            ("1.0.0-rust", CdpReply::eval_string("payload ok")),
            ("__mcpPW.reactSetInput(", CdpReply::eval_bool(true)),
        ])
        .await;
        let result = ReactSetInputTool
            .execute(&json!({"selector": "#in", "value": "v"}))
            .await;
        assert!(result.success, "unexpected error: {:?}", result.error);
        assert_eq!(result.data["success"], json!(true));
        session.disconnect().await;
    }

    #[tokio::test]
    async fn propagates_controller_error() {
        let session = TestSession::with_rules(&[
            ("1.0.0-rust", CdpReply::eval_string("payload ok")),
            ("__mcpPW.reactSetInput(", CdpReply::eval_bool(false)),
        ])
        .await;
        let result = ReactSetInputTool
            .execute(&json!({"selector": "#in", "value": "v"}))
            .await;
        assert!(!result.success);
        assert!(result.error.unwrap().contains("Element not found"));
        session.disconnect().await;
    }
}
