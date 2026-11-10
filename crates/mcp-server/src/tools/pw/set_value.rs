use crate::tools::pw::helpers::{lock_session, require_str};
use crate::tools::{McpTool, ToolResult};
use serde_json::{Value, json};

pub(super) struct SetValueTool;

impl SetValueTool {
    pub(super) fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for SetValueTool {
    fn name(&self) -> &str {
        "pw_set_value"
    }

    fn description(&self) -> &str {
        "Set the value of an input element in the WebView by CSS selector (without dispatching input events)"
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
        log::trace!("[pw_set_value] called with args: {args:?}");
        let selector = match require_str(args, "selector") {
            Ok(v) => v,
            Err(e) => {
                log::error!("[pw_set_value] error: {e:?}");
                return e;
            }
        };
        let value = match require_str(args, "value") {
            Ok(v) => v,
            Err(e) => {
                log::error!("[pw_set_value] error: {e:?}");
                return e;
            }
        };
        let result = match lock_session().await {
            Ok(mut guard) => {
                let session = guard.as_mut().expect("session guard checked");
                session.controller.set_value(selector, value).await
            }
            Err(e) => {
                log::error!("[pw_set_value] error: {e:?}");
                return e;
            }
        };
        match result {
            Ok(()) => {
                let mut data = serde_json::Map::new();
                data.insert("success".into(), json!(true));
                data.insert(
                    "message".into(),
                    json!(format!("Set value '{value}' on '{selector}'")),
                );
                log::trace!("[pw_set_value] completed successfully");
                ToolResult::ok(data)
            }
            Err(e) => {
                log::error!("[pw_set_value] error: {e:?}");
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
    fn exposes_set_value_definition() {
        let tool = SetValueTool;
        assert_eq!(tool.name(), "pw_set_value");
        assert_ne!(tool.description(), "");
        assert_eq!(
            tool.input_schema()["required"],
            json!(["selector", "value"])
        );
    }

    #[tokio::test]
    async fn rejects_missing_or_invalid_args() {
        let r = SetValueTool.execute(&json!({})).await;
        assert!(!r.success);
        assert_eq!(r.error.as_deref(), Some("selector is required"));
        let r = SetValueTool.execute(&json!({"selector": "#i"})).await;
        assert!(!r.success);
        assert_eq!(r.error.as_deref(), Some("value is required"));
    }

    #[tokio::test]
    async fn errors_without_session() {
        let _guard = session_test_guard().await;
        clear_session_for_test().await;
        let result = SetValueTool
            .execute(&json!({"selector": "#in", "value": "v"}))
            .await;
        assert!(!result.success);
        assert!(result.error.unwrap().contains("Not connected"));
    }

    #[tokio::test]
    async fn succeeds() {
        let session = TestSession::with_rules(&[
            ("1.0.0-rust", CdpReply::eval_string("payload ok")),
            ("__mcpPW.setValue(", CdpReply::eval_bool(true)),
        ])
        .await;
        let result = SetValueTool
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
            ("__mcpPW.setValue(", CdpReply::eval_bool(false)),
        ])
        .await;
        let result = SetValueTool
            .execute(&json!({"selector": "#in", "value": "v"}))
            .await;
        assert!(!result.success);
        assert!(result.error.unwrap().contains("Element not found"));
        session.disconnect().await;
    }
}
