//! Shared helpers for `pw_*` tools — reduces boilerplate for session locking.

use crate::tools::ToolResult;
use crate::webview::WebViewSession;

/// Lock the global WebView session and return a mutable guard, or a `ToolResult`
/// error if no WebView is connected. Callers should use the `pw_session!` macro
/// instead of calling this directly.
pub async fn lock_session() -> Result<
    tokio::sync::MutexGuard<'static, Option<crate::webview::WebViewSession>>,
    ToolResult,
> {
    match WebViewSession::lock().await {
        Ok(guard) => Ok(guard),
        Err(e) => Err(ToolResult::err(e)),
    }
}

/// Extract a required string argument, returning a `ToolResult` error if missing.
pub fn require_str<'a>(args: &'a serde_json::Value, key: &str) -> Result<&'a str, ToolResult> {
    args.get(key)
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| ToolResult::err(format!("{key} is required")))
}

/// Extract an optional string argument.
pub fn opt_str<'a>(args: &'a serde_json::Value, key: &str) -> Option<&'a str> {
    args.get(key).and_then(serde_json::Value::as_str)
}

/// Extract a numeric argument with a default.
pub fn opt_number(args: &serde_json::Value, key: &str, default: u64) -> u64 {
    args.get(key)
        .and_then(|v| v.as_f64())
        .map(|f| f as u64)
        .unwrap_or(default)
}
