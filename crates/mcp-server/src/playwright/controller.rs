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

/// High-level WebView automation over an existing CDP client.
#[derive(Debug)]
pub struct PlaywrightController {
    cdp: CdpClient,
    payload_installed: bool,
}

impl PlaywrightController {
    /// Create a controller bound to an existing CDP client.
    pub const fn new(cdp: CdpClient) -> Self {
        Self {
            cdp,
            payload_installed: false,
        }
    }

    /// Ensure the helper payload is injected. Idempotent — skips if already
    /// installed (verified by version check on the WebView side).
    async fn ensure_payload(&mut self) -> Result<(), String> {
        log::trace!(
            "[playwright_controller::ensure_payload] entered, installed={}",
            self.payload_installed
        );
        if !self.payload_installed {
            log::debug!(
                "[playwright_controller::ensure_payload] injecting JS payload v{}",
                super::PAYLOAD_VERSION
            );
            self.cdp.evaluate(super::PAYLOAD_JS).await.map_err(|e| {
                log::error!(
                    "[playwright_controller::ensure_payload] failed to inject payload: {e}"
                );
                e
            })?;
            self.payload_installed = true;
            log::info!("[playwright_controller::ensure_payload] payload injected successfully");
        }
        Ok(())
    }

    // --- Basic operations ---

    /// Check if the WebView is responsive and the page has finished loading.
    ///
    /// # Errors
    ///
    /// Returns `Err` if the CDP evaluate call fails.
    pub async fn health_check(&mut self) -> Result<bool, String> {
        log::trace!("[playwright_controller::health_check] entered");
        let result = self
            .cdp
            .evaluate("document.readyState")
            .await
            .map_err(|e| {
                log::error!("[playwright_controller::health_check] evaluate failed: {e}");
                e
            })?;
        let ready = result.get("value").and_then(|v| v.as_str()) == Some("complete");
        log::debug!("[playwright_controller::health_check] readyState complete: {ready}");
        Ok(ready)
    }

    /// Evaluate a JavaScript expression and return the raw CDP result object.
    ///
    /// # Errors
    ///
    /// Returns `Err` if the CDP evaluate call fails.
    pub async fn eval(&mut self, expression: &str) -> Result<Value, String> {
        log::trace!(
            "[playwright_controller::eval] entered with expression length: {}",
            expression.len()
        );
        self.cdp.evaluate(expression).await.map_err(|e| {
            log::error!("[playwright_controller::eval] evaluate failed: {e}");
            e
        })
    }

    /// Evaluate a JS expression and extract the `value` field from the CDP
    /// result. Returns `None` if the value is null or missing.
    async fn eval_value(&self, expression: &str) -> Result<Value, String> {
        log::trace!("[playwright_controller::eval_value] entered");
        let result = self.cdp.evaluate(expression).await.map_err(|e| {
            log::error!("[playwright_controller::eval_value] evaluate failed: {e}");
            e
        })?;
        Ok(result.get("value").cloned().unwrap_or(Value::Null))
    }

    /// Click an element by selector.
    ///
    /// # Errors
    ///
    /// Returns `Err` if the payload cannot be injected, the CDP evaluate call fails, or the element is not found.
    pub async fn click(&mut self, selector: &str) -> Result<(), String> {
        log::trace!("[playwright_controller::click] entered with selector={selector:?}");
        self.ensure_payload().await?;
        let result = self
            .cdp
            .evaluate(&format!(
                "(function() {{ const el = document.querySelector({selector:?}); if (el) {{ el.click(); return true; }} return false; }})()"
            ))
            .await
            .map_err(|e| {
                log::error!("[playwright_controller::click] evaluate failed for selector={selector:?}: {e}");
                e
            })?;
        if result.get("value").and_then(serde_json::Value::as_bool) != Some(true) {
            log::error!("[playwright_controller::click] element not found: {selector:?}");
            return Err(format!("Element not found: {selector}"));
        }
        log::debug!("[playwright_controller::click] clicked: {selector:?}");
        Ok(())
    }

    /// Fill an input field (sets value + dispatches input event).
    ///
    /// # Errors
    ///
    /// Returns `Err` if the payload cannot be injected, the CDP evaluate call fails, or the element is not found.
    pub async fn fill(&mut self, selector: &str, value: &str) -> Result<(), String> {
        log::trace!(
            "[playwright_controller::fill] entered with selector={selector:?}, value length: {}",
            value.len()
        );
        self.ensure_payload().await?;
        let result = self
            .cdp
            .evaluate(&format!(
                "(function() {{ const el = document.querySelector({selector:?}); if (el) {{ el.value = {value:?}; el.dispatchEvent(new Event('input', {{bubbles: true}})); el.dispatchEvent(new Event('change', {{bubbles: true}})); return true; }} return false; }})()"
            ))
            .await
            .map_err(|e| {
                log::error!("[playwright_controller::fill] evaluate failed for selector={selector:?}: {e}");
                e
            })?;
        if result.get("value").and_then(serde_json::Value::as_bool) != Some(true) {
            log::error!("[playwright_controller::fill] element not found: {selector:?}");
            return Err(format!("Element not found: {selector}"));
        }
        log::debug!("[playwright_controller::fill] filled: {selector:?}");
        Ok(())
    }

    /// Press a keyboard key (dispatches keydown + keyup).
    ///
    /// # Errors
    ///
    /// Returns `Err` if the CDP evaluate call fails.
    pub async fn press(&mut self, key: &str) -> Result<(), String> {
        log::trace!("[playwright_controller::press] entered with key={key:?}");
        self.cdp
            .evaluate(&format!(
                "(function() {{ document.dispatchEvent(new KeyboardEvent('keydown', {{key: {key:?}}})); document.dispatchEvent(new KeyboardEvent('keyup', {{key: {key:?}}})); }})()"
            ))
            .await
            .map_err(|e| {
                log::error!("[playwright_controller::press] evaluate failed for key={key:?}: {e}");
                e
            })?;
        log::debug!("[playwright_controller::press] pressed key: {key:?}");
        Ok(())
    }

    /// Get text content of an element.
    ///
    /// # Errors
    ///
    /// Returns `Err` if the payload cannot be injected or the CDP evaluate call fails.
    pub async fn get_text(&mut self, selector: &str) -> Result<String, String> {
        log::trace!("[playwright_controller::get_text] entered with selector={selector:?}");
        self.ensure_payload().await?;
        let val = self
            .eval_value(&format!("window.__mcpPW.getText({selector:?})"))
            .await?;
        let text = val.as_str().unwrap_or("").to_string();
        log::debug!(
            "[playwright_controller::get_text] text length: {} for {selector:?}",
            text.len()
        );
        Ok(text)
    }

    /// Query a single selector — returns element info JSON.
    ///
    /// # Errors
    ///
    /// Returns `Err` if the payload cannot be injected or the CDP evaluate call fails.
    pub async fn query_selector(&mut self, selector: &str) -> Result<Value, String> {
        log::trace!("[playwright_controller::query_selector] entered with selector={selector:?}");
        self.ensure_payload().await?;
        self.eval_value(&format!(
            "JSON.stringify(window.__mcpPW.querySelector({selector:?}))"
        ))
        .await
    }

    /// Query all matching elements — returns array of element info JSON.
    ///
    /// # Errors
    ///
    /// Returns `Err` if the payload cannot be injected or the CDP evaluate call fails.
    pub async fn query_selector_all(&mut self, selector: &str) -> Result<Value, String> {
        log::trace!(
            "[playwright_controller::query_selector_all] entered with selector={selector:?}"
        );
        self.ensure_payload().await?;
        self.eval_value(&format!(
            "JSON.stringify(window.__mcpPW.querySelectorAll({selector:?}))"
        ))
        .await
    }

    // --- Scrolling ---

    /// Scroll by relative offsets.
    ///
    /// # Errors
    ///
    /// Returns `Err` if the CDP evaluate call fails.
    pub async fn scroll(&mut self, x: i32, y: i32) -> Result<(), String> {
        log::trace!("[playwright_controller::scroll] entered with x={x}, y={y}");
        self.cdp
            .evaluate(&format!("window.scrollBy({x}, {y})"))
            .await
            .map_err(|e| {
                log::error!("[playwright_controller::scroll] evaluate failed: {e}");
                e
            })?;
        Ok(())
    }

    /// Scroll to absolute position.
    ///
    /// # Errors
    ///
    /// Returns `Err` if the CDP evaluate call fails.
    pub async fn scroll_to(&mut self, x: i32, y: i32) -> Result<(), String> {
        log::trace!("[playwright_controller::scroll_to] entered with x={x}, y={y}");
        self.cdp
            .evaluate(&format!("window.scrollTo({x}, {y})"))
            .await
            .map_err(|e| {
                log::error!("[playwright_controller::scroll_to] evaluate failed: {e}");
                e
            })?;
        Ok(())
    }

    /// Scroll an element into view.
    ///
    /// # Errors
    ///
    /// Returns `Err` if the payload cannot be injected, the CDP evaluate call fails, or the element is not found.
    pub async fn scroll_into_view(&mut self, selector: &str) -> Result<(), String> {
        log::trace!("[playwright_controller::scroll_into_view] entered with selector={selector:?}");
        self.ensure_payload().await?;
        let result = self
            .cdp
            .evaluate(&format!("window.__mcpPW.scrollIntoView({selector:?})"))
            .await
            .map_err(|e| {
                log::error!("[playwright_controller::scroll_into_view] evaluate failed for selector={selector:?}: {e}");
                e
            })?;
        if result.get("value").and_then(serde_json::Value::as_bool) != Some(true) {
            log::error!(
                "[playwright_controller::scroll_into_view] element not found: {selector:?}"
            );
            return Err(format!("Element not found: {selector}"));
        }
        log::debug!("[playwright_controller::scroll_into_view] scrolled into view: {selector:?}");
        Ok(())
    }

    // --- Page info ---

    /// Get page info (url, title, readyState).
    ///
    /// # Errors
    ///
    /// Returns `Err` if the CDP evaluate call fails.
    pub async fn get_page_info(&mut self) -> Result<Value, String> {
        log::trace!("[playwright_controller::get_page_info] entered");
        self.eval_value(
            "JSON.stringify({ url: location.href, title: document.title, readyState: document.readyState })",
        )
        .await
    }

    // --- Console logs ---

    /// Get collected console log entries.
    ///
    /// # Errors
    ///
    /// Returns `Err` if the payload cannot be injected or the CDP evaluate call fails.
    pub async fn get_console_log(&mut self) -> Result<Value, String> {
        log::trace!("[playwright_controller::get_console_log] entered");
        self.ensure_payload().await?;
        self.eval_value("JSON.stringify(window.__mcpPW.getConsoleLogs())")
            .await
    }

    /// Clear the console log buffer.
    ///
    /// # Errors
    ///
    /// Returns `Err` if the payload cannot be injected or the CDP evaluate call fails.
    pub async fn clear_console_log(&mut self) -> Result<(), String> {
        log::trace!("[playwright_controller::clear_console_log] entered");
        self.ensure_payload().await?;
        self.cdp
            .evaluate("window.__mcpPW.clearConsoleLogs()")
            .await
            .map_err(|e| {
                log::error!("[playwright_controller::clear_console_log] evaluate failed: {e}");
                e
            })?;
        Ok(())
    }

    // --- Script injection ---

    /// Inject arbitrary JavaScript into the page.
    ///
    /// # Errors
    ///
    /// Returns `Err` if the CDP evaluate call fails.
    pub async fn inject_script(&mut self, script: &str) -> Result<Value, String> {
        log::trace!(
            "[playwright_controller::inject_script] entered, script length: {}",
            script.len()
        );
        self.cdp.evaluate(script).await.map_err(|e| {
            log::error!("[playwright_controller::inject_script] evaluate failed: {e}");
            e
        })
    }

    // --- React introspection ---

    /// Get the React Fiber key for an element.
    ///
    /// # Errors
    ///
    /// Returns `Err` if the payload cannot be injected or the CDP evaluate call fails.
    pub async fn get_react_fiber_key(&mut self, selector: &str) -> Result<String, String> {
        log::trace!(
            "[playwright_controller::get_react_fiber_key] entered with selector={selector:?}"
        );
        self.ensure_payload().await?;
        let val = self
            .eval_value(&format!("window.__mcpPW.getReactFiberKey({selector:?})"))
            .await?;
        let key = val.as_str().unwrap_or("").to_string();
        log::debug!("[playwright_controller::get_react_fiber_key] key={key:?} for {selector:?}");
        Ok(key)
    }

    /// Get the React component tree for an element.
    ///
    /// # Errors
    ///
    /// Returns `Err` if the payload cannot be injected or the CDP evaluate call fails.
    pub async fn get_react_tree(&mut self, selector: &str) -> Result<Value, String> {
        log::trace!("[playwright_controller::get_react_tree] entered with selector={selector:?}");
        self.ensure_payload().await?;
        self.eval_value(&format!(
            "JSON.stringify(window.__mcpPW.getReactTree({selector:?}))"
        ))
        .await
    }

    /// Dump the full React tree from a root (defaults to body).
    ///
    /// # Errors
    ///
    /// Returns `Err` if the payload cannot be injected or the CDP evaluate call fails.
    pub async fn dump_react_tree(&mut self, selector: Option<&str>) -> Result<Value, String> {
        log::trace!("[playwright_controller::dump_react_tree] entered with selector={selector:?}");
        self.ensure_payload().await?;
        let expr = selector.map_or_else(
            || "JSON.stringify(window.__mcpPW.dumpReactTree(null))".to_string(),
            |s| format!("JSON.stringify(window.__mcpPW.dumpReactTree({s:?}))"),
        );
        self.eval_value(&expr).await
    }

    /// Click using React's synthetic event system via Fiber.
    ///
    /// # Errors
    ///
    /// Returns `Err` if the payload cannot be injected, the CDP evaluate call fails, or the element is not found.
    pub async fn react_click(&mut self, selector: &str) -> Result<(), String> {
        log::trace!("[playwright_controller::react_click] entered with selector={selector:?}");
        self.ensure_payload().await?;
        let result = self
            .cdp
            .evaluate(&format!("window.__mcpPW.reactClick({selector:?})"))
            .await
            .map_err(|e| {
                log::error!("[playwright_controller::react_click] evaluate failed for selector={selector:?}: {e}");
                e
            })?;
        if result.get("value").and_then(serde_json::Value::as_bool) != Some(true) {
            log::error!("[playwright_controller::react_click] element not found: {selector:?}");
            return Err(format!("Element not found: {selector}"));
        }
        log::debug!("[playwright_controller::react_click] clicked via React: {selector:?}");
        Ok(())
    }

    /// Set value on a React-controlled input via Fiber.
    ///
    /// # Errors
    ///
    /// Returns `Err` if the payload cannot be injected, the CDP evaluate call fails, or the element is not found.
    pub async fn react_set_input(&mut self, selector: &str, value: &str) -> Result<(), String> {
        log::trace!("[playwright_controller::react_set_input] entered with selector={selector:?}");
        self.ensure_payload().await?;
        let result = self
            .cdp
            .evaluate(&format!(
                "window.__mcpPW.reactSetInput({selector:?}, {value:?})"
            ))
            .await
            .map_err(|e| {
                log::error!("[playwright_controller::react_set_input] evaluate failed for selector={selector:?}: {e}");
                e
            })?;
        if result.get("value").and_then(serde_json::Value::as_bool) != Some(true) {
            log::error!("[playwright_controller::react_set_input] element not found: {selector:?}");
            return Err(format!("Element not found: {selector}"));
        }
        log::debug!("[playwright_controller::react_set_input] set input via React: {selector:?}");
        Ok(())
    }

    /// Select a React component and return its Fiber details.
    ///
    /// # Errors
    ///
    /// Returns `Err` if the payload cannot be injected or the CDP evaluate call fails.
    pub async fn select_react_component(&mut self, selector: &str) -> Result<Value, String> {
        log::trace!(
            "[playwright_controller::select_react_component] entered with selector={selector:?}"
        );
        self.ensure_payload().await?;
        self.eval_value(&format!(
            "JSON.stringify(window.__mcpPW.selectReactComponent({selector:?}))"
        ))
        .await
    }

    /// Set value without dispatching events.
    ///
    /// # Errors
    ///
    /// Returns `Err` if the payload cannot be injected, the CDP evaluate call fails, or the element is not found.
    pub async fn set_value(&mut self, selector: &str, value: &str) -> Result<(), String> {
        log::trace!("[playwright_controller::set_value] entered with selector={selector:?}");
        self.ensure_payload().await?;
        let result = self
            .cdp
            .evaluate(&format!("window.__mcpPW.setValue({selector:?}, {value:?})"))
            .await
            .map_err(|e| {
                log::error!("[playwright_controller::set_value] evaluate failed for selector={selector:?}: {e}");
                e
            })?;
        if result.get("value").and_then(serde_json::Value::as_bool) != Some(true) {
            log::error!("[playwright_controller::set_value] element not found: {selector:?}");
            return Err(format!("Element not found: {selector}"));
        }
        log::debug!("[playwright_controller::set_value] set value: {selector:?}");
        Ok(())
    }

    /// Find all interactive elements on the page.
    ///
    /// # Errors
    ///
    /// Returns `Err` if the payload cannot be injected or the CDP evaluate call fails.
    pub async fn find_interactive(&mut self) -> Result<Value, String> {
        log::trace!("[playwright_controller::find_interactive] entered");
        self.ensure_payload().await?;
        self.eval_value("JSON.stringify(window.__mcpPW.findInteractive())")
            .await
    }

    // --- Wait operations ---

    /// Wait for an element matching the selector to appear.
    ///
    /// # Errors
    ///
    /// Returns `Err` if a CDP evaluate call fails or the timeout elapses before the element appears.
    pub async fn wait_for_selector(
        &mut self,
        selector: &str,
        timeout_ms: u64,
    ) -> Result<(), String> {
        log::trace!(
            "[playwright_controller::wait_for_selector] entered with selector={selector:?}, timeout={timeout_ms}ms"
        );
        let deadline = std::time::Instant::now() + Duration::from_millis(timeout_ms);
        loop {
            let result = self
                .cdp
                .evaluate(&format!(
                    "(function() {{ return document.querySelector({selector:?}) !== null; }})()"
                ))
                .await
                .map_err(|e| {
                    log::error!("[playwright_controller::wait_for_selector] evaluate failed: {e}");
                    e
                })?;
            if result.get("value").and_then(serde_json::Value::as_bool) == Some(true) {
                log::debug!(
                    "[playwright_controller::wait_for_selector] element found: {selector:?}"
                );
                return Ok(());
            }
            if std::time::Instant::now() >= deadline {
                log::error!(
                    "[playwright_controller::wait_for_selector] timed out after {timeout_ms}ms waiting for '{selector}'"
                );
                return Err(format!(
                    "wait_for_selector timed out after {timeout_ms}ms waiting for '{selector}'"
                ));
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
    }

    /// Wait for the text content of an element to change from the original.
    ///
    /// # Errors
    ///
    /// Returns `Err` if a CDP evaluate call fails or the timeout elapses before the text changes.
    pub async fn wait_for_text_change(
        &mut self,
        selector: &str,
        original_text: &str,
        timeout_ms: u64,
    ) -> Result<String, String> {
        log::trace!(
            "[playwright_controller::wait_for_text_change] entered with selector={selector:?}, timeout={timeout_ms}ms"
        );
        let deadline = std::time::Instant::now() + Duration::from_millis(timeout_ms);
        loop {
            let result = self
                .cdp
                .evaluate(&format!(
                    "(function() {{ const el = document.querySelector({selector:?}); return el ? (el.textContent || '').trim() : null; }})()"
                ))
                .await
                .map_err(|e| {
                    log::error!("[playwright_controller::wait_for_text_change] evaluate failed: {e}");
                    e
                })?;
            let current = result.get("value").and_then(|v| v.as_str()).unwrap_or("");
            if current != original_text {
                log::debug!(
                    "[playwright_controller::wait_for_text_change] text changed for {selector:?}"
                );
                return Ok(current.to_string());
            }
            if std::time::Instant::now() >= deadline {
                log::error!(
                    "[playwright_controller::wait_for_text_change] timed out after {timeout_ms}ms — text remained '{original_text}'"
                );
                return Err(format!(
                    "wait_for_text_change timed out after {timeout_ms}ms — text remained '{original_text}'"
                ));
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
    }

    /// Wait for network activity to become idle (no pending requests).
    ///
    /// # Errors
    ///
    /// Returns `Err` if a CDP evaluate call fails or the timeout elapses while requests are still pending.
    pub async fn wait_for_network_idle(&mut self, timeout_ms: u64) -> Result<(), String> {
        log::trace!(
            "[playwright_controller::wait_for_network_idle] entered with timeout={timeout_ms}ms"
        );
        self.ensure_payload().await?;
        let deadline = std::time::Instant::now() + Duration::from_millis(timeout_ms);
        loop {
            let result = self
                .cdp
                .evaluate("window.__mcpPW.getPendingNetworkRequests()")
                .await
                .map_err(|e| {
                    log::error!(
                        "[playwright_controller::wait_for_network_idle] evaluate failed: {e}"
                    );
                    e
                })?;
            let pending = result
                .get("value")
                .and_then(serde_json::Value::as_i64)
                .unwrap_or(0);
            if pending == 0 {
                log::debug!("[playwright_controller::wait_for_network_idle] network idle");
                return Ok(());
            }
            if std::time::Instant::now() >= deadline {
                log::error!(
                    "[playwright_controller::wait_for_network_idle] timed out after {timeout_ms}ms — {pending} requests still pending"
                );
                return Err(format!(
                    "wait_for_network_idle timed out after {timeout_ms}ms — {pending} requests still pending"
                ));
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
    }

    /// Wait for a React component to re-render (monitored via MutationObserver).
    ///
    /// # Errors
    ///
    /// Returns `Err` if a CDP evaluate call fails or the timeout elapses before a React update is observed.
    pub async fn wait_for_react_update(
        &mut self,
        selector: &str,
        timeout_ms: u64,
    ) -> Result<(), String> {
        log::trace!(
            "[playwright_controller::wait_for_react_update] entered with selector={selector:?}, timeout={timeout_ms}ms"
        );
        self.ensure_payload().await?;
        let initial = self
            .eval_value("window.__mcpPW.getReactCommitCounter()")
            .await?
            .as_i64()
            .unwrap_or(0);
        log::debug!(
            "[playwright_controller::wait_for_react_update] initial commit counter: {initial}"
        );
        let deadline = std::time::Instant::now() + Duration::from_millis(timeout_ms);
        loop {
            let current = self
                .eval_value("window.__mcpPW.getReactCommitCounter()")
                .await?
                .as_i64()
                .unwrap_or(0);
            if current > initial {
                log::debug!(
                    "[playwright_controller::wait_for_react_update] React updated: counter {initial} → {current}"
                );
                return Ok(());
            }
            if std::time::Instant::now() >= deadline {
                log::error!(
                    "[playwright_controller::wait_for_react_update] timed out after {timeout_ms}ms waiting for '{selector}'"
                );
                return Err(format!(
                    "wait_for_react_update timed out after {timeout_ms}ms waiting for '{selector}'"
                ));
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
    }

    /// Poll a JS expression until it returns a truthy value or times out.
    ///
    /// # Errors
    ///
    /// Returns `Err` if a CDP evaluate call fails or the timeout elapses before the expression returns truthy.
    pub async fn poll_eval(
        &mut self,
        expression: &str,
        timeout_ms: u64,
        interval_ms: u64,
    ) -> Result<Value, String> {
        log::trace!(
            "[playwright_controller::poll_eval] entered with timeout={timeout_ms}ms, interval={interval_ms}ms"
        );
        let deadline = std::time::Instant::now() + Duration::from_millis(timeout_ms);
        loop {
            let result = self.cdp.evaluate(expression).await.map_err(|e| {
                log::error!("[playwright_controller::poll_eval] evaluate failed: {e}");
                e
            })?;
            let value = result.get("value").cloned().unwrap_or(Value::Null);
            if value_truthy(&value) {
                log::debug!("[playwright_controller::poll_eval] expression returned truthy value");
                return Ok(value);
            }
            if std::time::Instant::now() >= deadline {
                log::error!(
                    "[playwright_controller::poll_eval] timed out after {timeout_ms}ms — expression never returned truthy"
                );
                return Err(format!(
                    "poll_eval timed out after {timeout_ms}ms — expression never returned truthy"
                ));
            }
            tokio::time::sleep(Duration::from_millis(interval_ms.max(50))).await;
        }
    }

    /// Close the underlying CDP connection.
    pub fn close(&self) {
        log::trace!("[playwright_controller::close] entered");
        self.cdp.close();
    }
}

/// Check if a CDP result value is truthy (mirrors JS truthiness for common types).
fn value_truthy(v: &Value) -> bool {
    log::trace!("[playwright_controller::value_truthy] entered");
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::webview::testkit::{CdpReply, FakeCdp, connect_cdp};
    use serde_json::json;

    /// Reply that satisfies the one-shot `PAYLOAD_JS` injection eval.
    const PAYLOAD_OK: CdpReply = CdpReply::Result(Value::Null);

    /// Connect a [`PlaywrightController`] to a fresh [`FakeCdp`].
    async fn controller() -> (FakeCdp, PlaywrightController) {
        let (server, client) = connect_cdp().await;
        (server, PlaywrightController::new(client))
    }

    /// Assert an expression was sent to the fake CDP server.
    fn saw_expression(server: &FakeCdp, needle: &str) {
        let requests = server.requests();
        assert!(
            requests.iter().any(|r| r.to_string().contains(needle)),
            "no request containing {needle:?}: {requests:?}"
        );
    }

    // --- payload injection ---

    #[tokio::test]
    async fn ensure_payload_runs_once_and_surfaces_errors() {
        let (server, mut c) = controller().await;
        server.script(&[
            CdpReply::eval_string("installed"),
            CdpReply::eval_bool(true),
            CdpReply::eval_bool(true),
        ]);
        // First payload-needing call injects; second does not re-inject.
        c.click("#a").await.unwrap();
        c.click("#b").await.unwrap();
        let evals = server
            .requests()
            .iter()
            .filter(|r| r.to_string().contains("1.0.0-rust"))
            .count();
        assert_eq!(evals, 1, "payload must be injected exactly once");

        // A failing payload eval propagates before the method eval runs.
        let (server2, client2) = connect_cdp().await;
        server2.script(&[CdpReply::Error("payload boom".to_string())]);
        let mut c2 = PlaywrightController::new(client2);
        let err = c2.click("#x").await.unwrap_err();
        assert!(err.contains("payload boom"), "unexpected: {err}");
    }

    // --- basic operations ---

    #[tokio::test]
    async fn health_check_reports_ready_state() {
        let (server, mut c) = controller().await;
        server.script(&[
            CdpReply::eval_string("complete"),
            CdpReply::eval_string("loading"),
        ]);
        assert!(c.health_check().await.unwrap());
        assert!(!c.health_check().await.unwrap());
        server.script(&[CdpReply::Error("cdp down".to_string())]);
        assert!(c.health_check().await.is_err());
    }

    #[tokio::test]
    async fn eval_returns_result_and_errors() {
        let (server, mut c) = controller().await;
        server.script(&[
            CdpReply::eval_value(json!(21)),
            CdpReply::Error("eval boom".to_string()),
        ]);
        let result = c.eval("21 * 2").await.unwrap();
        assert_eq!(result["value"], json!(21));
        assert!(c.eval("bad()").await.is_err());
    }

    #[tokio::test]
    async fn click_ok_not_found_and_error() {
        let (server, mut c) = controller().await;
        server.script(&[
            PAYLOAD_OK,
            CdpReply::eval_bool(true),
            CdpReply::eval_bool(false),
            CdpReply::Error("cdp boom".to_string()),
        ]);
        c.click("#btn").await.unwrap();
        let err = c.click("#missing").await.unwrap_err();
        assert!(err.contains("Element not found"), "unexpected: {err}");
        assert!(c.click("#btn").await.is_err());
        saw_expression(&server, "el.click()");
    }

    #[tokio::test]
    async fn fill_ok_not_found_and_error() {
        let (server, mut c) = controller().await;
        server.script(&[
            PAYLOAD_OK,
            CdpReply::eval_bool(true),
            CdpReply::eval_bool(false),
            CdpReply::Error("cdp boom".to_string()),
        ]);
        c.fill("#in", "hello").await.unwrap();
        assert!(c.fill("#missing", "x").await.is_err());
        assert!(c.fill("#in", "x").await.is_err());
        saw_expression(&server, "dispatchEvent");
    }

    #[tokio::test]
    async fn press_ok_and_error() {
        let (server, mut c) = controller().await;
        server.script(&[
            CdpReply::eval_bool(true),
            CdpReply::Error("cdp boom".to_string()),
        ]);
        c.press("Enter").await.unwrap();
        assert!(c.press("Tab").await.is_err());
        saw_expression(&server, "KeyboardEvent");
    }

    #[tokio::test]
    async fn get_text_variants() {
        let (server, mut c) = controller().await;
        server.script(&[
            PAYLOAD_OK,
            CdpReply::eval_string("hello world"),
            CdpReply::eval_value(json!(42)),
            CdpReply::Error("cdp boom".to_string()),
        ]);
        assert_eq!(c.get_text("#t").await.unwrap(), "hello world");
        // Non-string value - empty string.
        assert_eq!(c.get_text("#t").await.unwrap(), "");
        assert!(c.get_text("#t").await.is_err());
        saw_expression(&server, "__mcpPW.getText(");
    }

    #[tokio::test]
    async fn query_selector_returns_value() {
        let (server, mut c) = controller().await;
        server.script(&[
            PAYLOAD_OK,
            CdpReply::eval_string("{\"id\": 3}"),
            CdpReply::Error("cdp boom".to_string()),
        ]);
        let v = c.query_selector("#q").await.unwrap();
        assert_eq!(v, json!("{\"id\": 3}"));
        assert!(c.query_selector("#q").await.is_err());
        saw_expression(&server, "querySelector(");
    }

    #[tokio::test]
    async fn query_selector_all_returns_value() {
        let (server, mut c) = controller().await;
        server.script(&[
            PAYLOAD_OK,
            CdpReply::eval_string("[{\"id\": 1}]"),
            CdpReply::Error("cdp boom".to_string()),
        ]);
        let v = c.query_selector_all(".item").await.unwrap();
        assert_eq!(v, json!("[{\"id\": 1}]"));
        assert!(c.query_selector_all(".item").await.is_err());
        saw_expression(&server, "querySelectorAll(");
    }

    // --- scrolling ---

    #[tokio::test]
    async fn scroll_ok_and_error() {
        let (server, mut c) = controller().await;
        server.script(&[
            CdpReply::eval_bool(true),
            CdpReply::Error("cdp boom".to_string()),
        ]);
        c.scroll(10, -20).await.unwrap();
        assert!(c.scroll(0, 0).await.is_err());
        saw_expression(&server, "window.scrollBy(");
    }

    #[tokio::test]
    async fn scroll_to_ok_and_error() {
        let (server, mut c) = controller().await;
        server.script(&[
            CdpReply::eval_bool(true),
            CdpReply::Error("cdp boom".to_string()),
        ]);
        c.scroll_to(100, 200).await.unwrap();
        assert!(c.scroll_to(0, 0).await.is_err());
        saw_expression(&server, "window.scrollTo(");
    }

    #[tokio::test]
    async fn scroll_into_view_ok_not_found_and_error() {
        let (server, mut c) = controller().await;
        server.script(&[
            PAYLOAD_OK,
            CdpReply::eval_bool(true),
            CdpReply::eval_bool(false),
            CdpReply::Error("cdp boom".to_string()),
        ]);
        c.scroll_into_view("#s").await.unwrap();
        assert!(c.scroll_into_view("#missing").await.is_err());
        assert!(c.scroll_into_view("#s").await.is_err());
        saw_expression(&server, "scrollIntoView(");
    }

    // --- page info / console / injection ---

    #[tokio::test]
    async fn get_page_info_returns_value() {
        let (server, mut c) = controller().await;
        server.script(&[
            CdpReply::eval_string("{\"url\":\"http://x/\"}"),
            CdpReply::Error("cdp boom".to_string()),
        ]);
        let v = c.get_page_info().await.unwrap();
        assert_eq!(v, json!("{\"url\":\"http://x/\"}"));
        assert!(c.get_page_info().await.is_err());
        saw_expression(&server, "location.href");
    }

    #[tokio::test]
    async fn console_log_methods() {
        let (server, mut c) = controller().await;
        server.script(&[
            PAYLOAD_OK,
            CdpReply::eval_string("[{\"level\":\"log\"}]"),
            CdpReply::eval_bool(true),
            CdpReply::Error("cdp boom".to_string()),
        ]);
        let v = c.get_console_log().await.unwrap();
        assert_eq!(v, json!("[{\"level\":\"log\"}]"));
        c.clear_console_log().await.unwrap();
        assert!(c.clear_console_log().await.is_err());
        saw_expression(&server, "getConsoleLogs()");
        saw_expression(&server, "clearConsoleLogs()");
    }

    #[tokio::test]
    async fn inject_script_returns_result_object() {
        let (server, mut c) = controller().await;
        server.script(&[
            CdpReply::eval_value(json!({"done": true})),
            CdpReply::Error("cdp boom".to_string()),
        ]);
        let v = c.inject_script("window.x = 1").await.unwrap();
        assert_eq!(v["value"]["done"], json!(true));
        assert!(c.inject_script("bad()").await.is_err());
    }

    // --- React introspection ---

    #[tokio::test]
    async fn react_helpers() {
        let (server, mut c) = controller().await;
        // Payload injection happens once; subsequent calls consume one reply each.
        server.script(&[
            PAYLOAD_OK,
            CdpReply::eval_string("fiber-key-1"),
            CdpReply::eval_string("{\"name\":\"App\"}"),
            CdpReply::eval_string("tree-json"),
            CdpReply::eval_string("sel-json"),
            CdpReply::eval_string("[\"a\"]"),
            CdpReply::Error("cdp boom".to_string()),
        ]);
        assert_eq!(c.get_react_fiber_key("#el").await.unwrap(), "fiber-key-1");
        let tree = c.get_react_tree("#el").await.unwrap();
        assert_eq!(tree, json!("{\"name\":\"App\"}"));
        assert_eq!(c.dump_react_tree(None).await.unwrap(), json!("tree-json"));
        assert_eq!(
            c.dump_react_tree(Some("#root")).await.unwrap(),
            json!("sel-json")
        );
        let interactive = c.find_interactive().await.unwrap();
        assert_eq!(interactive, json!("[\"a\"]"));
        assert!(c.find_interactive().await.is_err());
        saw_expression(&server, "dumpReactTree(null)");
        // Requests are matched against their JSON serialization, where the
        // selector's quotes are escaped — needle without quotes.
        saw_expression(&server, "#root");
    }

    #[tokio::test]
    async fn fiber_key_non_string_yields_empty() {
        let (server, mut c) = controller().await;
        server.script(&[PAYLOAD_OK, CdpReply::eval_value(Value::Null)]);
        assert_eq!(c.get_react_fiber_key("#el").await.unwrap(), "");
    }

    #[tokio::test]
    async fn react_click_ok_not_found_and_error() {
        let (server, mut c) = controller().await;
        server.script(&[
            PAYLOAD_OK,
            CdpReply::eval_bool(true),
            CdpReply::eval_bool(false),
            CdpReply::Error("cdp boom".to_string()),
        ]);
        c.react_click("#btn").await.unwrap();
        assert!(c.react_click("#missing").await.is_err());
        assert!(c.react_click("#btn").await.is_err());
        saw_expression(&server, "reactClick(");
    }

    #[tokio::test]
    async fn react_set_input_ok_not_found_and_error() {
        let (server, mut c) = controller().await;
        server.script(&[
            PAYLOAD_OK,
            CdpReply::eval_bool(true),
            CdpReply::eval_bool(false),
            CdpReply::Error("cdp boom".to_string()),
        ]);
        c.react_set_input("#in", "v").await.unwrap();
        assert!(c.react_set_input("#missing", "v").await.is_err());
        assert!(c.react_set_input("#in", "v").await.is_err());
        saw_expression(&server, "reactSetInput(");
    }

    #[tokio::test]
    async fn select_react_component_returns_value() {
        let (server, mut c) = controller().await;
        server.script(&[
            PAYLOAD_OK,
            CdpReply::eval_string("{\"fiber\":1}"),
            CdpReply::Error("cdp boom".to_string()),
        ]);
        let v = c.select_react_component("#el").await.unwrap();
        assert_eq!(v, json!("{\"fiber\":1}"));
        assert!(c.select_react_component("#el").await.is_err());
        saw_expression(&server, "selectReactComponent(");
    }

    #[tokio::test]
    async fn set_value_ok_not_found_and_error() {
        let (server, mut c) = controller().await;
        server.script(&[
            PAYLOAD_OK,
            CdpReply::eval_bool(true),
            CdpReply::eval_bool(false),
            CdpReply::Error("cdp boom".to_string()),
        ]);
        c.set_value("#in", "v").await.unwrap();
        assert!(c.set_value("#missing", "v").await.is_err());
        assert!(c.set_value("#in", "v").await.is_err());
        saw_expression(&server, "setValue(");
    }

    // --- wait operations ---

    #[tokio::test]
    async fn wait_for_selector_finds_times_out_and_errors() {
        let (server, mut c) = controller().await;
        // Found on the second poll.
        server.script(&[CdpReply::eval_bool(false), CdpReply::eval_bool(true)]);
        c.wait_for_selector("#el", 10_000).await.unwrap();

        // Persistent false + tiny timeout - timeout error.
        server.add_rule("!== null", CdpReply::eval_bool(false));
        let err = c.wait_for_selector("#never", 50).await.unwrap_err();
        assert!(err.contains("timed out"), "unexpected: {err}");

        // Evaluate error propagates immediately.
        server.script(&[CdpReply::Error("cdp boom".to_string())]);
        assert!(c.wait_for_selector("#el", 10_000).await.is_err());
    }

    #[tokio::test]
    async fn wait_for_text_change_detects_timeout_and_error() {
        let (server, mut c) = controller().await;
        // Text stays "old" twice, then changes.
        server.script(&[
            CdpReply::eval_string("old"),
            CdpReply::eval_string("old"),
            CdpReply::eval_string("new text"),
        ]);
        let text = c.wait_for_text_change("#t", "old", 10_000).await.unwrap();
        assert_eq!(text, "new text");

        // Persistent same text + tiny timeout - timeout error.
        server.add_rule("textContent", CdpReply::eval_string("same"));
        let err = c.wait_for_text_change("#t", "same", 50).await.unwrap_err();
        assert!(err.contains("timed out"), "unexpected: {err}");

        // Evaluate error propagates.
        server.script(&[CdpReply::Error("cdp boom".to_string())]);
        assert!(c.wait_for_text_change("#t", "x", 10_000).await.is_err());
    }

    #[tokio::test]
    async fn wait_for_network_idle_variants() {
        let (server, mut c) = controller().await;
        server.add_rule("getPendingNetworkRequests", CdpReply::eval_i64(2));
        // Pending count drains to zero.
        server.script(&[PAYLOAD_OK, CdpReply::eval_i64(3), CdpReply::eval_i64(0)]);
        c.wait_for_network_idle(10_000).await.unwrap();

        // Rule keeps reporting pending - timeout.
        let err = c.wait_for_network_idle(50).await.unwrap_err();
        assert!(err.contains("timed out"), "unexpected: {err}");

        // Evaluate error propagates (payload already installed, so the
        // scripted Error is consumed directly by the loop eval).
        server.script(&[CdpReply::Error("cdp boom".to_string())]);
        assert!(c.wait_for_network_idle(10_000).await.is_err());
    }

    #[tokio::test]
    async fn wait_for_react_update_variants() {
        let (server, mut c) = controller().await;
        server.add_rule("getReactCommitCounter", CdpReply::eval_i64(1));
        // Counter advances past the initial value.
        server.script(&[
            PAYLOAD_OK,
            CdpReply::eval_i64(5),
            CdpReply::eval_i64(5),
            CdpReply::eval_i64(9),
        ]);
        c.wait_for_react_update("#el", 10_000).await.unwrap();

        // Counter never advances - timeout.
        let err = c.wait_for_react_update("#el", 50).await.unwrap_err();
        assert!(err.contains("timed out"), "unexpected: {err}");

        // Initial-counter eval error propagates (payload already installed).
        server.script(&[CdpReply::Error("cdp boom".to_string())]);
        assert!(c.wait_for_react_update("#el", 10_000).await.is_err());
    }

    #[tokio::test]
    async fn poll_eval_variants() {
        let (server, mut c) = controller().await;
        // Truthy on first poll.
        server.script(&[CdpReply::eval_bool(true)]);
        let v = c.poll_eval("window.ready", 5_000, 50).await.unwrap();
        assert_eq!(v, json!(true));

        // Falsy once, then truthy.
        server.script(&[
            CdpReply::eval_bool(false),
            CdpReply::eval_value(json!("done")),
        ]);
        let v = c.poll_eval("window.state", 5_000, 50).await.unwrap();
        assert_eq!(v, json!("done"));

        // Never truthy - timeout.
        server.add_rule("neverTruthy", CdpReply::eval_bool(false));
        let err = c.poll_eval("neverTruthy", 60, 50).await.unwrap_err();
        assert!(err.contains("timed out"), "unexpected: {err}");

        // Evaluate error propagates.
        server.script(&[CdpReply::Error("cdp boom".to_string())]);
        assert!(c.poll_eval("x", 5_000, 50).await.is_err());
    }

    #[tokio::test]
    async fn close_terminates_client() {
        let (_server, c) = controller().await;
        c.close();
        // Sends after close fail (writer exited or channel closed).
        let mut c2 = c;
        let result = c2.eval("1").await;
        assert!(result.is_err(), "expected error after close: {result:?}");
    }

    // --- value_truthy ---

    #[test]
    fn value_truthy_covers_all_variants() {
        assert!(!value_truthy(&Value::Null));
        assert!(value_truthy(&json!(true)));
        assert!(!value_truthy(&json!(false)));
        assert!(value_truthy(&json!(1)));
        assert!(!value_truthy(&json!(0)));
        assert!(value_truthy(&json!(0.5)));
        assert!(value_truthy(&json!("x")));
        assert!(!value_truthy(&json!("")));
        assert!(value_truthy(&json!([1])));
        assert!(!value_truthy(&json!([])));
        assert!(value_truthy(&json!({"a": 1})));
        assert!(!value_truthy(&json!({})));
    }
}
