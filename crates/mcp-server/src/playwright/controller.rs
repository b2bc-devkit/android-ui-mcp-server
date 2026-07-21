//! Playwright controller — high-level WebView automation via CDP.
//!
//! Replaces `src/playwright/controller.ts`. Provides click, fill, eval,
//! scroll, React tree introspection, console log management, network idle
//! tracking, and wait operations.
//!
//! The injected JS payload (`payload.rs`) is stored as a string constant and
//! injected via `Runtime.evaluate` on first use.

use crate::webview::CdpClient;
use serde_json::Value;
use std::time::Duration;

pub struct PlaywrightController {
    cdp: CdpClient,
    payload_installed: bool,
}

impl PlaywrightController {
    pub const fn new(cdp: CdpClient) -> Self {
        Self {
            cdp,
            payload_installed: false,
        }
    }

    /// Ensure the helper payload is injected. Idempotent — skips if already
    /// installed (verified by version check on the WebView side).
    async fn ensure_payload(&mut self) -> Result<(), String> {
        if !self.payload_installed {
            let _ = self.cdp.evaluate(super::PAYLOAD_JS).await?;
            self.payload_installed = true;
        }
        Ok(())
    }

    // --- Basic operations ---

    /// Check if the WebView is responsive and the page has finished loading.
    pub async fn health_check(&mut self) -> Result<bool, String> {
        let result = self.cdp.evaluate("document.readyState").await?;
        Ok(result.get("value").and_then(|v| v.as_str()) == Some("complete"))
    }

    /// Evaluate a JavaScript expression and return the raw CDP result object.
    pub async fn eval(&mut self, expression: &str) -> Result<Value, String> {
        self.cdp.evaluate(expression).await
    }

    /// Evaluate a JS expression and extract the `value` field from the CDP
    /// result. Returns `None` if the value is null or missing.
    async fn eval_value(&self, expression: &str) -> Result<Value, String> {
        let result = self.cdp.evaluate(expression).await?;
        Ok(result.get("value").cloned().unwrap_or(Value::Null))
    }

    /// Click an element by selector.
    pub async fn click(&mut self, selector: &str) -> Result<(), String> {
        self.ensure_payload().await?;
        let result = self
            .cdp
            .evaluate(&format!(
                "(function() {{ const el = document.querySelector({selector:?}); if (el) {{ el.click(); return true; }} return false; }})()"
            ))
            .await?;
        if result.get("value").and_then(serde_json::Value::as_bool) != Some(true) {
            return Err(format!("Element not found: {selector}"));
        }
        Ok(())
    }

    /// Fill an input field (sets value + dispatches input event).
    pub async fn fill(&mut self, selector: &str, value: &str) -> Result<(), String> {
        self.ensure_payload().await?;
        let result = self
            .cdp
            .evaluate(&format!(
                "(function() {{ const el = document.querySelector({selector:?}); if (el) {{ el.value = {value:?}; el.dispatchEvent(new Event('input', {{bubbles: true}})); el.dispatchEvent(new Event('change', {{bubbles: true}})); return true; }} return false; }})()"
            ))
            .await?;
        if result.get("value").and_then(serde_json::Value::as_bool) != Some(true) {
            return Err(format!("Element not found: {selector}"));
        }
        Ok(())
    }

    /// Press a keyboard key (dispatches keydown + keyup).
    pub async fn press(&mut self, key: &str) -> Result<(), String> {
        self.cdp
            .evaluate(&format!(
                "(function() {{ document.dispatchEvent(new KeyboardEvent('keydown', {{key: {key:?}}})); document.dispatchEvent(new KeyboardEvent('keyup', {{key: {key:?}}})); }})()"
            ))
            .await?;
        Ok(())
    }

    /// Get text content of an element.
    pub async fn get_text(&mut self, selector: &str) -> Result<String, String> {
        self.ensure_payload().await?;
        let val = self
            .eval_value(&format!("window.__mcpPW.getText({selector:?})"))
            .await?;
        Ok(val.as_str().unwrap_or("").to_string())
    }

    /// Query a single selector — returns element info JSON.
    pub async fn query_selector(&mut self, selector: &str) -> Result<Value, String> {
        self.ensure_payload().await?;
        self.eval_value(&format!(
            "JSON.stringify(window.__mcpPW.querySelector({selector:?}))"
        ))
        .await
    }

    /// Query all matching elements — returns array of element info JSON.
    pub async fn query_selector_all(&mut self, selector: &str) -> Result<Value, String> {
        self.ensure_payload().await?;
        self.eval_value(&format!(
            "JSON.stringify(window.__mcpPW.querySelectorAll({selector:?}))"
        ))
        .await
    }

    // --- Scrolling ---

    /// Scroll by relative offsets.
    pub async fn scroll(&mut self, x: i32, y: i32) -> Result<(), String> {
        self.cdp
            .evaluate(&format!("window.scrollBy({x}, {y})"))
            .await?;
        Ok(())
    }

    /// Scroll to absolute position.
    pub async fn scroll_to(&mut self, x: i32, y: i32) -> Result<(), String> {
        self.cdp
            .evaluate(&format!("window.scrollTo({x}, {y})"))
            .await?;
        Ok(())
    }

    /// Scroll an element into view.
    pub async fn scroll_into_view(&mut self, selector: &str) -> Result<(), String> {
        self.ensure_payload().await?;
        let result = self
            .cdp
            .evaluate(&format!("window.__mcpPW.scrollIntoView({selector:?})"))
            .await?;
        if result.get("value").and_then(serde_json::Value::as_bool) != Some(true) {
            return Err(format!("Element not found: {selector}"));
        }
        Ok(())
    }

    // --- Page info ---

    /// Get page info (url, title, readyState).
    pub async fn get_page_info(&mut self) -> Result<Value, String> {
        self.eval_value(
            "JSON.stringify({ url: location.href, title: document.title, readyState: document.readyState })",
        )
        .await
    }

    // --- Console logs ---

    /// Get collected console log entries.
    pub async fn get_console_log(&mut self) -> Result<Value, String> {
        self.ensure_payload().await?;
        self.eval_value("JSON.stringify(window.__mcpPW.getConsoleLogs())")
            .await
    }

    /// Clear the console log buffer.
    pub async fn clear_console_log(&mut self) -> Result<(), String> {
        self.ensure_payload().await?;
        self.cdp
            .evaluate("window.__mcpPW.clearConsoleLogs()")
            .await?;
        Ok(())
    }

    // --- Script injection ---

    /// Inject arbitrary JavaScript into the page.
    pub async fn inject_script(&mut self, script: &str) -> Result<Value, String> {
        self.cdp.evaluate(script).await
    }

    // --- React introspection ---

    /// Get the React Fiber key for an element.
    pub async fn get_react_fiber_key(&mut self, selector: &str) -> Result<String, String> {
        self.ensure_payload().await?;
        let val = self
            .eval_value(&format!("window.__mcpPW.getReactFiberKey({selector:?})"))
            .await?;
        Ok(val.as_str().unwrap_or("").to_string())
    }

    /// Get the React component tree for an element.
    pub async fn get_react_tree(&mut self, selector: &str) -> Result<Value, String> {
        self.ensure_payload().await?;
        self.eval_value(&format!(
            "JSON.stringify(window.__mcpPW.getReactTree({selector:?}))"
        ))
        .await
    }

    /// Dump the full React tree from a root (defaults to body).
    pub async fn dump_react_tree(&mut self, selector: Option<&str>) -> Result<Value, String> {
        self.ensure_payload().await?;
        let expr = selector.map_or_else(
            || "JSON.stringify(window.__mcpPW.dumpReactTree(null))".to_string(),
            |s| format!("JSON.stringify(window.__mcpPW.dumpReactTree({s:?}))"),
        );
        self.eval_value(&expr).await
    }

    /// Click using React's synthetic event system via Fiber.
    pub async fn react_click(&mut self, selector: &str) -> Result<(), String> {
        self.ensure_payload().await?;
        let result = self
            .cdp
            .evaluate(&format!("window.__mcpPW.reactClick({selector:?})"))
            .await?;
        if result.get("value").and_then(serde_json::Value::as_bool) != Some(true) {
            return Err(format!("Element not found: {selector}"));
        }
        Ok(())
    }

    /// Set value on a React-controlled input via Fiber.
    pub async fn react_set_input(&mut self, selector: &str, value: &str) -> Result<(), String> {
        self.ensure_payload().await?;
        let result = self
            .cdp
            .evaluate(&format!(
                "window.__mcpPW.reactSetInput({selector:?}, {value:?})"
            ))
            .await?;
        if result.get("value").and_then(serde_json::Value::as_bool) != Some(true) {
            return Err(format!("Element not found: {selector}"));
        }
        Ok(())
    }

    /// Select a React component and return its Fiber details.
    pub async fn select_react_component(&mut self, selector: &str) -> Result<Value, String> {
        self.ensure_payload().await?;
        self.eval_value(&format!(
            "JSON.stringify(window.__mcpPW.selectReactComponent({selector:?}))"
        ))
        .await
    }

    /// Set value without dispatching events.
    pub async fn set_value(&mut self, selector: &str, value: &str) -> Result<(), String> {
        self.ensure_payload().await?;
        let result = self
            .cdp
            .evaluate(&format!("window.__mcpPW.setValue({selector:?}, {value:?})"))
            .await?;
        if result.get("value").and_then(serde_json::Value::as_bool) != Some(true) {
            return Err(format!("Element not found: {selector}"));
        }
        Ok(())
    }

    /// Find all interactive elements on the page.
    pub async fn find_interactive(&mut self) -> Result<Value, String> {
        self.ensure_payload().await?;
        self.eval_value("JSON.stringify(window.__mcpPW.findInteractive())")
            .await
    }

    // --- Wait operations ---

    /// Wait for an element matching the selector to appear.
    pub async fn wait_for_selector(
        &mut self,
        selector: &str,
        timeout_ms: u64,
    ) -> Result<(), String> {
        let deadline = std::time::Instant::now() + Duration::from_millis(timeout_ms);
        loop {
            let result = self
                .cdp
                .evaluate(&format!(
                    "(function() {{ return document.querySelector({selector:?}) !== null; }})()"
                ))
                .await?;
            if result.get("value").and_then(serde_json::Value::as_bool) == Some(true) {
                return Ok(());
            }
            if std::time::Instant::now() >= deadline {
                return Err(format!(
                    "wait_for_selector timed out after {timeout_ms}ms waiting for '{selector}'"
                ));
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
    }

    /// Wait for the text content of an element to change from the original.
    pub async fn wait_for_text_change(
        &mut self,
        selector: &str,
        original_text: &str,
        timeout_ms: u64,
    ) -> Result<String, String> {
        let deadline = std::time::Instant::now() + Duration::from_millis(timeout_ms);
        loop {
            let result = self
                .cdp
                .evaluate(&format!(
                    "(function() {{ const el = document.querySelector({selector:?}); return el ? (el.textContent || '').trim() : null; }})()"
                ))
                .await?;
            let current = result.get("value").and_then(|v| v.as_str()).unwrap_or("");
            if current != original_text {
                return Ok(current.to_string());
            }
            if std::time::Instant::now() >= deadline {
                return Err(format!(
                    "wait_for_text_change timed out after {timeout_ms}ms — text remained '{original_text}'"
                ));
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
    }

    /// Wait for network activity to become idle (no pending requests).
    pub async fn wait_for_network_idle(&mut self, timeout_ms: u64) -> Result<(), String> {
        self.ensure_payload().await?;
        let deadline = std::time::Instant::now() + Duration::from_millis(timeout_ms);
        loop {
            let result = self
                .cdp
                .evaluate("window.__mcpPW.getPendingNetworkRequests()")
                .await?;
            let pending = result
                .get("value")
                .and_then(serde_json::Value::as_i64)
                .unwrap_or(0);
            if pending == 0 {
                return Ok(());
            }
            if std::time::Instant::now() >= deadline {
                return Err(format!(
                    "wait_for_network_idle timed out after {timeout_ms}ms — {pending} requests still pending"
                ));
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
    }

    /// Wait for a React component to re-render (monitored via MutationObserver).
    pub async fn wait_for_react_update(
        &mut self,
        selector: &str,
        timeout_ms: u64,
    ) -> Result<(), String> {
        self.ensure_payload().await?;
        let initial = self
            .eval_value("window.__mcpPW.getReactCommitCounter()")
            .await?
            .as_i64()
            .unwrap_or(0);
        let deadline = std::time::Instant::now() + Duration::from_millis(timeout_ms);
        loop {
            let current = self
                .eval_value("window.__mcpPW.getReactCommitCounter()")
                .await?
                .as_i64()
                .unwrap_or(0);
            if current > initial {
                return Ok(());
            }
            if std::time::Instant::now() >= deadline {
                return Err(format!(
                    "wait_for_react_update timed out after {timeout_ms}ms waiting for '{selector}'"
                ));
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
    }

    /// Poll a JS expression until it returns a truthy value or times out.
    pub async fn poll_eval(
        &mut self,
        expression: &str,
        timeout_ms: u64,
        interval_ms: u64,
    ) -> Result<Value, String> {
        let deadline = std::time::Instant::now() + Duration::from_millis(timeout_ms);
        loop {
            let result = self.cdp.evaluate(expression).await?;
            let value = result.get("value").cloned().unwrap_or(Value::Null);
            if value_truthy(&value) {
                return Ok(value);
            }
            if std::time::Instant::now() >= deadline {
                return Err(format!(
                    "poll_eval timed out after {timeout_ms}ms — expression never returned truthy"
                ));
            }
            tokio::time::sleep(Duration::from_millis(interval_ms.max(50))).await;
        }
    }

    /// Close the underlying CDP connection.
    pub fn close(&self) {
        self.cdp.close();
    }
}

/// Check if a CDP result value is truthy (mirrors JS truthiness for common types).
fn value_truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}
