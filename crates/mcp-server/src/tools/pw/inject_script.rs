use crate::tools::pw::helpers::{lock_session, require_str};
use crate::tools::{McpTool, ToolResult};
use serde_json::{Value, json};

pub(super) struct InjectScriptTool;

impl InjectScriptTool {
    pub(super) fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for InjectScriptTool {
    fn name(&self) -> &str {
        "pw_inject_script"
    }

    fn description(&self) -> &str {
        "Inject a JavaScript script into the WebView page"
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "script": {
                    "type": "string",
                    "description": "JavaScript code to inject into the page"
                },
                "serial": {
                    "type": "string",
                    "description": "Device serial number (optional — uses default device if omitted)"
                }
            },
            "required": ["script"]
        })
    }

    async fn execute(&self, args: &Value) -> ToolResult {
        log::trace!("[pw_inject_script] called with args: {args:?}");
        let script = match require_str(args, "script") {
            Ok(v) => v,
            Err(e) => {
                log::error!("[pw_inject_script] error: {e:?}");
                return e;
            }
        };
        let result = match lock_session().await {
            Ok(mut guard) => {
                let session = guard.as_mut().expect("session guard checked");
                session.controller.inject_script(script).await
            }
            Err(e) => {
                log::error!("[pw_inject_script] error: {e:?}");
                return e;
            }
        };
        match result {
            Ok(result) => {
                let mut data = serde_json::Map::new();
                data.insert("success".into(), json!(true));
                data.insert("result".into(), result);
                log::trace!("[pw_inject_script] completed successfully");
                ToolResult::ok(data)
            }
            Err(e) => {
                log::error!("[pw_inject_script] error: {e:?}");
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
    fn exposes_inject_script_definition() {
        let tool = InjectScriptTool;
        assert_eq!(tool.name(), "pw_inject_script");
        assert_ne!(tool.description(), "");
        assert_eq!(tool.input_schema()["required"], json!(["script"]));
    }

    #[tokio::test]
    async fn rejects_missing_or_invalid_args() {
        let r = InjectScriptTool.execute(&json!({})).await;
        assert!(!r.success);
        assert_eq!(r.error.as_deref(), Some("script is required"));
    }

    #[tokio::test]
    async fn errors_without_session() {
        let _guard = session_test_guard().await;
        clear_session_for_test().await;
        let result = InjectScriptTool
            .execute(&json!({"script": "window.injected = 1"}))
            .await;
        assert!(!result.success);
        assert!(result.error.unwrap().contains("Not connected"));
    }

    #[tokio::test]
    async fn succeeds() {
        let session =
            TestSession::with_rules(&[("window.injected", CdpReply::eval_value(json!(null)))])
                .await;
        let result = InjectScriptTool
            .execute(&json!({"script": "window.injected = 1"}))
            .await;
        assert!(result.success, "unexpected error: {:?}", result.error);
        assert_eq!(result.data["success"], json!(true));
        session.disconnect().await;
    }

    #[tokio::test]
    async fn propagates_controller_error() {
        let session = TestSession::with_rules(&[(
            "window.injected",
            CdpReply::Error("cdp boom".to_string()),
        )])
        .await;
        let result = InjectScriptTool
            .execute(&json!({"script": "window.injected = 1"}))
            .await;
        assert!(!result.success);
        assert!(result.error.unwrap().contains("cdp boom"));
        session.disconnect().await;
    }
}
