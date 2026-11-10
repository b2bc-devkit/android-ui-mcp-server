use crate::tools::pw::helpers::{lock_session, require_str};
use crate::tools::{McpTool, ToolResult};
use serde_json::{Value, json};

pub(super) struct PressTool;

impl PressTool {
    pub(super) fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for PressTool {
    fn name(&self) -> &str {
        "pw_press"
    }

    fn description(&self) -> &str {
        "Press a keyboard key in the WebView (dispatches keydown + keyup events)"
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "key": {
                    "type": "string",
                    "description": "Key to press (e.g. 'Enter', 'Escape', 'Tab')"
                },
                "serial": {
                    "type": "string",
                    "description": "Device serial number (optional — uses default device if omitted)"
                }
            },
            "required": ["key"]
        })
    }

    async fn execute(&self, args: &Value) -> ToolResult {
        log::trace!("[pw_press] called with args: {args:?}");
        let key = match require_str(args, "key") {
            Ok(v) => v,
            Err(e) => {
                log::error!("[pw_press] error: {e:?}");
                return e;
            }
        };
        let result = match lock_session().await {
            Ok(mut guard) => {
                let session = guard.as_mut().expect("session guard checked");
                session.controller.press(key).await
            }
            Err(e) => {
                log::error!("[pw_press] error: {e:?}");
                return e;
            }
        };
        match result {
            Ok(()) => {
                let mut data = serde_json::Map::new();
                data.insert("success".into(), json!(true));
                data.insert("message".into(), json!(format!("Pressed key: {key}")));
                log::trace!("[pw_press] completed successfully");
                ToolResult::ok(data)
            }
            Err(e) => {
                log::error!("[pw_press] error: {e:?}");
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
    fn exposes_ress_definition() {
        let tool = PressTool;
        assert_eq!(tool.name(), "pw_press");
        assert_ne!(tool.description(), "");
        assert_eq!(tool.input_schema()["required"], json!(["key"]));
    }

    #[tokio::test]
    async fn rejects_missing_or_invalid_args() {
        let r = PressTool.execute(&json!({})).await;
        assert!(!r.success);
        assert_eq!(r.error.as_deref(), Some("key is required"));
    }

    #[tokio::test]
    async fn errors_without_session() {
        let _guard = session_test_guard().await;
        clear_session_for_test().await;
        let result = PressTool.execute(&json!({"key": "Enter"})).await;
        assert!(!result.success);
        assert!(result.error.unwrap().contains("Not connected"));
    }

    #[tokio::test]
    async fn succeeds() {
        let session =
            TestSession::with_rules(&[("KeyboardEvent", CdpReply::eval_bool(true))]).await;
        let result = PressTool.execute(&json!({"key": "Enter"})).await;
        assert!(result.success, "unexpected error: {:?}", result.error);
        assert_eq!(result.data["message"], json!("Pressed key: Enter"));
        session.disconnect().await;
    }

    #[tokio::test]
    async fn propagates_controller_error() {
        let session =
            TestSession::with_rules(&[("KeyboardEvent", CdpReply::Error("cdp boom".to_string()))])
                .await;
        let result = PressTool.execute(&json!({"key": "Enter"})).await;
        assert!(!result.success);
        assert!(result.error.unwrap().contains("cdp boom"));
        session.disconnect().await;
    }
}
