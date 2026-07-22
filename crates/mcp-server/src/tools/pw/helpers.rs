//! Shared helpers for `pw_*` tools — reduces boilerplate for session locking.

use crate::tools::ToolResult;
use crate::webview::WebViewSession;

/// Lock the global WebView session and return a mutable guard, or a `ToolResult`
/// error if no WebView is connected. Callers should use the `pw_session!` macro
/// instead of calling this directly.
pub async fn lock_session(
) -> Result<tokio::sync::MutexGuard<'static, Option<crate::webview::WebViewSession>>, ToolResult> {
    match WebViewSession::lock().await {
        Ok(guard) => Ok(guard),
        Err(e) => Err(ToolResult::err(e)),
    }
}

/// Extract a required string argument, returning a `ToolResult` error if missing.
#[allow(clippy::option_if_let_else)]
pub fn require_str<'a>(args: &'a serde_json::Value, key: &str) -> Result<&'a str, ToolResult> {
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
pub fn opt_str<'a>(args: &'a serde_json::Value, key: &str) -> Option<&'a str> {
    args.get(key).and_then(serde_json::Value::as_str)
}

/// Extract a numeric argument with a default.
/// Rejects negative values and values exceeding u64 range to prevent
/// negative-to-huge-u64 cast issues (e.g. -100 → 18446744073709455016).
/// Caps at 300_000 (5 minutes) to prevent resource exhaustion from
/// unreasonably large timeout/interval values.
pub fn opt_number(args: &serde_json::Value, key: &str, default: u64) -> u64 {
    args.get(key)
        .and_then(serde_json::Value::as_f64)
        .filter(|f| *f >= 0.0 && *f <= u64::MAX as f64)
        .map_or(default, |f| (f as u64).min(300_000))
}
