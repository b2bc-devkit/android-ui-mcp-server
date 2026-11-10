use crate::tools::pw::helpers::lock_session;
use crate::tools::{McpTool, ToolResult};
use serde_json::{Value, json};

pub(super) struct ScrollTool;

impl ScrollTool {
    pub(super) fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl McpTool for ScrollTool {
    fn name(&self) -> &str {
        "pw_scroll"
    }

    fn description(&self) -> &str {
        "Scroll the WebView by relative x and y offsets"
    }

    fn input_schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "x": {
                    "type": "number",
                    "description": "Horizontal scroll offset (default 0)",
                    "default": 0
                },
                "y": {
                    "type": "number",
                    "description": "Vertical scroll offset (default 0)",
                    "default": 0
                },
                "serial": {
                    "type": "string",
                    "description": "Device serial number (optional — uses default device if omitted)"
                }
            },
            "required": []
        })
    }

    #[expect(
        clippy::as_conversions,
        clippy::cast_possible_truncation,
        reason = "f64->i32 coordinate cast is safe: values verified finite and within i32 range immediately above"
    )]
    async fn execute(&self, args: &Value) -> ToolResult {
        log::trace!("[pw_scroll] called with args: {args:?}");
        // Use as_f64 directly (not opt_number) to support negative offsets.
        let x_f = args.get("x").and_then(Value::as_f64).unwrap_or(0.0);
        let y_f = args.get("y").and_then(Value::as_f64).unwrap_or(0.0);
        if !x_f.is_finite() || !y_f.is_finite() {
            log::error!("[pw_scroll] x and y must be finite numbers");
            return ToolResult::err("x and y must be finite numbers");
        }
        if x_f > f64::from(i32::MAX)
            || x_f < f64::from(i32::MIN)
            || y_f > f64::from(i32::MAX)
            || y_f < f64::from(i32::MIN)
        {
            log::error!("[pw_scroll] x and y must be within i32 range");
            return ToolResult::err("x and y must be within i32 range");
        }
        let x = x_f as i32;
        let y = y_f as i32;
        let result = match lock_session().await {
            Ok(mut guard) => {
                let session = guard.as_mut().expect("session guard checked");
                session.controller.scroll(x, y).await
            }
            Err(e) => {
                log::error!("[pw_scroll] error: {e:?}");
                return e;
            }
        };
        match result {
            Ok(()) => {
                let mut data = serde_json::Map::new();
                data.insert("success".into(), json!(true));
                data.insert("message".into(), json!(format!("Scrolled by ({x}, {y})")));
                log::trace!("[pw_scroll] completed successfully");
                ToolResult::ok(data)
            }
            Err(e) => {
                log::error!("[pw_scroll] error: {e:?}");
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
    fn exposes_scroll_definition() {
        let tool = ScrollTool;
        assert_eq!(tool.name(), "pw_scroll");
        assert_ne!(tool.description(), "");
        assert_eq!(tool.input_schema()["required"], json!([]));
    }

    #[tokio::test]
    async fn rejects_missing_or_invalid_args() {
        let r = ScrollTool.execute(&json!({"x": 1e20, "y": 0})).await;
        assert!(!r.success);
        assert_eq!(r.error.as_deref(), Some("x and y must be within i32 range"));
    }

    #[tokio::test]
    async fn errors_without_session() {
        let _guard = session_test_guard().await;
        clear_session_for_test().await;
        let result = ScrollTool.execute(&json!({"x": 10, "y": -20})).await;
        assert!(!result.success);
        assert!(result.error.unwrap().contains("Not connected"));
    }

    #[tokio::test]
    async fn succeeds() {
        let session =
            TestSession::with_rules(&[("window.scrollBy(", CdpReply::eval_bool(true))]).await;
        let result = ScrollTool.execute(&json!({"x": 10, "y": -20})).await;
        assert!(result.success, "unexpected error: {:?}", result.error);
        assert_eq!(result.data["message"], json!("Scrolled by (10, -20)"));
        session.disconnect().await;
    }

    #[tokio::test]
    async fn propagates_controller_error() {
        let session = TestSession::with_rules(&[(
            "window.scrollBy(",
            CdpReply::Error("cdp boom".to_string()),
        )])
        .await;
        let result = ScrollTool.execute(&json!({"x": 1, "y": 2})).await;
        assert!(!result.success);
        assert!(result.error.unwrap().contains("cdp boom"));
        session.disconnect().await;
    }
}
