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
