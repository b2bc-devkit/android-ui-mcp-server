//! Playwright controller — high-level WebView automation via CDP.
//!
//! Replaces `src/playwright/controller.ts`. Provides click, fill, eval,
//! scroll, React tree introspection, and wait operations.
//!
//! The injected JS payload (`src/playwright/payload.ts`) remains JavaScript —
//! it's stored as a string constant and injected via `Runtime.evaluate`.

use crate::webview::CdpClient;
use serde_json::Value;

/// The injected JS payload for React Fiber introspection and element queries.
/// This is the Rust-embedded version of `src/playwright/payload.ts`.
/// For now, a minimal version — the full payload will be ported via `include_str!`.
const PAYLOAD_JS: &str = r"
(function() {
  window.__mcpPW = {
    querySelector: (selector) => document.querySelector(selector),
    querySelectorAll: (selector) => Array.from(document.querySelectorAll(selector)),
    getText: (selector) => {
      const el = document.querySelector(selector);
      return el ? el.textContent : null;
    },
    getReactFiberKey: (el) => {
      if (!el) return null;
      return Object.keys(el).find(k => k.startsWith('__reactFiber') || k.startsWith('__reactInternalInstance'));
    },
    getReactTree: (selector) => {
      const el = document.querySelector(selector);
      if (!el) return null;
      const key = window.__mcpPW.getReactFiberKey(el);
      if (!key) return null;
      let fiber = el[key];
      return fiber ? { type: String(fiber.type?.displayName || fiber.type?.name || fiber.type || 'unknown'), props: fiber.memoizedProps } : null;
    }
  };
  return 'payload installed';
})();
";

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

    async fn ensure_payload(&mut self) -> Result<(), String> {
        if !self.payload_installed {
            let _ = self.cdp.evaluate(PAYLOAD_JS).await?;
            self.payload_installed = true;
        }
        Ok(())
    }

    /// Check if the WebView is responsive.
    pub async fn health_check(&mut self) -> Result<bool, String> {
        let result = self.cdp.evaluate("document.readyState").await?;
        // evaluate() returns the CDP "result" object: {"type": "string", "value": "complete"}
        Ok(result.get("value").and_then(|v| v.as_str()) == Some("complete"))
    }

    /// Evaluate a JavaScript expression.
    pub async fn eval(&mut self, expression: &str) -> Result<Value, String> {
        self.cdp.evaluate(expression).await
    }

    /// Click an element by selector.
    pub async fn click(&mut self, selector: &str) -> Result<(), String> {
        self.ensure_payload().await?;
        self.cdp.evaluate(&format!(
            "(function() {{ const el = document.querySelector({selector:?}); if (el) {{ el.click(); return true; }} return false; }})()"
        ))
        .await?;
        Ok(())
    }

    /// Fill an input field.
    pub async fn fill(&mut self, selector: &str, value: &str) -> Result<(), String> {
        self.cdp.evaluate(&format!(
            "(function() {{ const el = document.querySelector({selector:?}); if (el) {{ el.value = {value:?}; el.dispatchEvent(new Event('input', {{bubbles: true}})); return true; }} return false; }})()"
        ))
        .await?;
        Ok(())
    }

    /// Press a key.
    pub async fn press(&mut self, key: &str) -> Result<(), String> {
        self.cdp.evaluate(&format!(
            "(function() {{ document.dispatchEvent(new KeyboardEvent('keydown', {{key: {key:?}}})); document.dispatchEvent(new KeyboardEvent('keyup', {{key: {key:?}}})); }})()"
        ))
        .await?;
        Ok(())
    }

    /// Get text content of an element.
    pub async fn get_text(&mut self, selector: &str) -> Result<String, String> {
        self.ensure_payload().await?;
        let result = self
            .cdp
            .evaluate(&format!("window.__mcpPW.getText({selector:?})"))
            .await?;
        // evaluate() returns the CDP "result" object: {"type": "string", "value": "..."}
        let text = result.get("value").and_then(|v| v.as_str()).unwrap_or("");
        Ok(text.to_string())
    }

    /// Query a single selector.
    pub async fn query_selector(&mut self, selector: &str) -> Result<Value, String> {
        self.cdp.query_selector(selector).await
    }

    /// Scroll the page.
    pub async fn scroll(&mut self, x: i32, y: i32) -> Result<(), String> {
        self.cdp
            .evaluate(&format!("window.scroll({x}, {y})"))
            .await?;
        Ok(())
    }

    /// Get page info.
    pub async fn get_page_info(&mut self) -> Result<Value, String> {
        self.cdp.evaluate(
            "JSON.stringify({ url: location.href, title: document.title, readyState: document.readyState })"
        )
        .await
    }

    /// Get React component tree for an element.
    pub async fn get_react_tree(&mut self, selector: &str) -> Result<Value, String> {
        self.ensure_payload().await?;
        self.cdp
            .evaluate(&format!(
                "JSON.stringify(window.__mcpPW.getReactTree({selector:?}))"
            ))
            .await
    }
}
