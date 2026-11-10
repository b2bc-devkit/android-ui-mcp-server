use crate::tools::pw::helpers::lock_session;
use crate::tools::{McpTool, ToolResult};
use serde_json::{Value, json};

pub(super) struct GetPageInfoTool;

impl GetPageInfoTool {
    pub(super) fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for GetPageInfoTool {
    fn name(&self) -> &str {
        "pw_get_page_info"
    }

    fn description(&self) -> &str {
        "Get information about the current WebView page (URL, title, readyState)"
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "serial": {
                    "type": "string",
                    "description": "Device serial number (optional — uses default device if omitted)"
                }
            },
            "required": []
        })
    }

    async fn execute(&self, _args: &Value) -> ToolResult {
        log::trace!("[pw_get_page_info] called with args: {_args:?}");
        let result = match lock_session().await {
            Ok(mut guard) => {
                let session = guard.as_mut().expect("session guard checked");
                session.controller.get_page_info().await
            }
            Err(e) => {
                log::error!("[pw_get_page_info] error: {e:?}");
                return e;
            }
        };
        match result {
            Ok(info) => {
                let mut data = serde_json::Map::new();
                data.insert("success".into(), json!(true));
                data.insert("pageInfo".into(), info);
                log::trace!("[pw_get_page_info] completed successfully");
                ToolResult::ok(data)
            }
            Err(e) => {
                log::error!("[pw_get_page_info] error: {e:?}");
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
    fn exposes_get_page_info_definition() {
        let tool = GetPageInfoTool;
        assert_eq!(tool.name(), "pw_get_page_info");
        assert_ne!(tool.description(), "");
        assert_eq!(tool.input_schema()["required"], json!([]));
    }

    #[tokio::test]
    async fn errors_without_session() {
        let _guard = session_test_guard().await;
        clear_session_for_test().await;
        let result = GetPageInfoTool.execute(&json!({})).await;
        assert!(!result.success);
        assert!(result.error.unwrap().contains("Not connected"));
    }

    #[tokio::test]
    async fn succeeds() {
        let session = TestSession::with_rules(&[(
            "location.href",
            CdpReply::eval_value(json!({"url": "http://x/", "title": "t"})),
        )])
        .await;
        let result = GetPageInfoTool.execute(&json!({})).await;
        assert!(result.success, "unexpected error: {:?}", result.error);
        assert_eq!(result.data["pageInfo"]["url"], json!("http://x/"));
        session.disconnect().await;
    }

    #[tokio::test]
    async fn propagates_controller_error() {
        let session =
            TestSession::with_rules(&[("location.href", CdpReply::Error("cdp boom".to_string()))])
                .await;
        let result = GetPageInfoTool.execute(&json!({})).await;
        assert!(!result.success);
        assert!(result.error.unwrap().contains("cdp boom"));
        session.disconnect().await;
    }
}
