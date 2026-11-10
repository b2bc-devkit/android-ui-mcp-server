use crate::tools::pw::helpers::lock_session;
use crate::tools::{McpTool, ToolResult};
use serde_json::{Value, json};

pub(super) struct HealthCheckTool;

impl HealthCheckTool {
    pub(super) fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for HealthCheckTool {
    fn name(&self) -> &str {
        "pw_health_check"
    }

    fn description(&self) -> &str {
        "Check if the WebView is responsive and the page has finished loading"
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
        log::trace!("[pw_health_check] called with args: {_args:?}");
        let result = match lock_session().await {
            Ok(mut guard) => {
                let session = guard.as_mut().expect("session guard checked");
                let connected_package = session.connected_package.clone();
                match session.controller.health_check().await {
                    Ok(healthy) => Ok((healthy, connected_package)),
                    Err(e) => Err(e),
                }
            }
            Err(e) => {
                log::error!("[pw_health_check] error: {e:?}");
                return e;
            }
        };
        match result {
            Ok((healthy, connected_package)) => {
                let mut data = serde_json::Map::new();
                data.insert("success".into(), json!(true));
                data.insert("healthy".into(), json!(healthy));
                data.insert("connectedPackage".into(), json!(connected_package));
                log::trace!("[pw_health_check] completed successfully");
                ToolResult::ok(data)
            }
            Err(e) => {
                log::error!("[pw_health_check] error: {e:?}");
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
    fn exposes_health_check_definition() {
        let tool = HealthCheckTool;
        assert_eq!(tool.name(), "pw_health_check");
        assert_ne!(tool.description(), "");
        assert_eq!(tool.input_schema()["required"], json!([]));
    }

    #[tokio::test]
    async fn errors_without_session() {
        let _guard = session_test_guard().await;
        clear_session_for_test().await;
        let result = HealthCheckTool.execute(&json!({})).await;
        assert!(!result.success);
        assert!(result.error.unwrap().contains("Not connected"));
    }

    #[tokio::test]
    async fn succeeds() {
        let session =
            TestSession::with_rules(&[("document.readyState", CdpReply::eval_string("complete"))])
                .await;
        let result = HealthCheckTool.execute(&json!({})).await;
        assert!(result.success, "unexpected error: {:?}", result.error);
        assert_eq!(result.data["healthy"], json!(true));
        assert_eq!(result.data["connectedPackage"], json!("com.test.app"));
        session.disconnect().await;
    }

    #[tokio::test]
    async fn propagates_controller_error() {
        let session = TestSession::with_rules(&[(
            "document.readyState",
            CdpReply::Error("cdp boom".to_string()),
        )])
        .await;
        let result = HealthCheckTool.execute(&json!({})).await;
        assert!(!result.success);
        assert!(result.error.unwrap().contains("cdp boom"));
        session.disconnect().await;
    }
}
