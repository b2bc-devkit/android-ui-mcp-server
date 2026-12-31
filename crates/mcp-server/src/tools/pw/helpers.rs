//! Shared helpers for `pw_*` tools — reduces boilerplate for session locking.

use crate::tools::ToolResult;
use crate::webview::WebViewSession;

/// Lock the global WebView session and return a mutable guard, or a `ToolResult`
/// error if no WebView is connected. Callers should use the `pw_session!` macro
/// instead of calling this directly.
pub(crate) async fn lock_session()
-> Result<tokio::sync::MutexGuard<'static, Option<crate::webview::WebViewSession>>, ToolResult> {
    match WebViewSession::lock().await {
        Ok(guard) => Ok(guard),
        Err(e) => Err(ToolResult::err(e)),
    }
}

/// Clone the session's controller handle while holding the session lock only
/// for the duration of the clone. Long-running operations (waits, polls) MUST
/// use this instead of holding the guard across the wait: the controller is
/// concurrency-safe (the CDP connection is an actor that multiplexes commands
/// by message id), and holding the lock across a multi-second poll starves
/// every other WebView command — including the very interactions the wait is
/// waiting for — until it times out.
pub(crate) async fn clone_controller() -> Result<crate::playwright::PlaywrightController, ToolResult>
{
    let guard = lock_session().await?;
    let session = guard.as_ref().expect("session guard checked");
    let controller = session.controller.clone();
    drop(guard);
    Ok(controller)
}

/// Extract a required string argument, returning a `ToolResult` error if missing.
#[expect(
    clippy::option_if_let_else,
    reason = "if-let-else is clearer than map_or_else for early-return ToolResult"
)]
pub(crate) fn require_str<'a>(
    args: &'a serde_json::Value,
    key: &str,
) -> Result<&'a str, ToolResult> {
    log::trace!("[pw_helpers] require_str: key={key}");
    if let Some(v) = args.get(key).and_then(serde_json::Value::as_str) {
        log::trace!("[pw_helpers] require_str found: key={key} value={v}");
        Ok(v)
    } else {
        log::error!("[pw_helpers] require_str missing required argument: key={key}");
        Err(ToolResult::err(format!("{key} is required")))
    }
}

/// Extract an optional string argument.
pub(crate) fn opt_str<'a>(args: &'a serde_json::Value, key: &str) -> Option<&'a str> {
    args.get(key).and_then(serde_json::Value::as_str)
}

/// Extract a numeric argument with a default.
/// Rejects negative values and values exceeding u64 range to prevent
/// negative-to-huge-u64 cast issues (e.g. -100 → 18446744073709455016).
/// Caps at 300_000 (5 minutes) to prevent resource exhaustion from
/// unreasonably large timeout/interval values.
#[expect(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "u64::MAX bound comparison needs f64; f->u64 cast is range-filtered to [0, u64::MAX] above"
)]
pub(crate) fn opt_number(args: &serde_json::Value, key: &str, default: u64) -> u64 {
    args.get(key)
        .and_then(serde_json::Value::as_f64)
        .filter(|f| *f >= 0.0 && *f <= u64::MAX as f64)
        .map_or(default, |f| (f as u64).min(300_000))
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::significant_drop_tightening,
        reason = "session_test_guard/TestSession are RAII guards held for the whole test"
    )]
    use super::*;
    use crate::webview::clear_session_for_test;
    use crate::webview::testkit::{TestSession, session_test_guard};
    use serde_json::json;

    #[test]
    fn require_str_returns_value_or_error() {
        let args = json!({"key": "value", "num": 5});
        assert_eq!(require_str(&args, "key").unwrap(), "value");
        let err = require_str(&args, "missing").unwrap_err();
        assert!(!err.success);
        assert_eq!(err.error.as_deref(), Some("missing is required"));
        // Non-string values are rejected too.
        assert!(require_str(&args, "num").is_err());
    }

    #[test]
    fn opt_str_returns_option() {
        let args = json!({"key": "value", "num": 5});
        assert_eq!(opt_str(&args, "key"), Some("value"));
        assert_eq!(opt_str(&args, "missing"), None);
        assert_eq!(opt_str(&args, "num"), None);
    }

    #[test]
    fn opt_number_applies_default_bounds_and_cap() {
        assert_eq!(opt_number(&json!({}), "k", 7), 7);
        assert_eq!(opt_number(&json!({"k": 42}), "k", 7), 42);
        assert_eq!(opt_number(&json!({"k": 100.9}), "k", 7), 100);
        // Negative and non-numeric fall back to the default.
        assert_eq!(opt_number(&json!({"k": -5}), "k", 7), 7);
        assert_eq!(opt_number(&json!({"k": "x"}), "k", 7), 7);
        // Values above u64 range fall back to the default.
        assert_eq!(opt_number(&json!({"k": 1e20}), "k", 7), 7);
        // In-range values above 300_000 are capped.
        assert_eq!(opt_number(&json!({"k": 400_000}), "k", 7), 300_000);
    }

    #[tokio::test]
    async fn lock_session_errors_without_session_and_locks_with_one() {
        {
            let _guard = session_test_guard().await;
            clear_session_for_test().await;
            let err = lock_session().await.unwrap_err();
            assert!(!err.success);
            assert!(err.error.unwrap().contains("Not connected"));
        }
        // TestSession acquires the session-test lock itself.
        let session = TestSession::connect().await;
        {
            let guard = lock_session().await.unwrap();
            assert!(guard.is_some());
        }
        session.disconnect().await;
    }
}
