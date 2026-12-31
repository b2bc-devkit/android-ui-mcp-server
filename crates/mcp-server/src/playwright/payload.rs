//! Injected JavaScript payload for WebView automation.
//!
//! Establishes `window.__mcpPW` with helper methods for selector queries,
//! React Fiber introspection, interactive element discovery, console log
//! capture, and network-idle tracking. Mirrors the relevant subset of
//! `src/playwright/payload.ts` from the TypeScript implementation.

/// Semantic version of the injected payload. Used to detect stale injections
/// and force re-injection when the payload changes.
pub const PAYLOAD_VERSION: &str = "1.0.0-rust";

/// The full JS payload injected via `Runtime.evaluate` on first use.
pub const PAYLOAD_JS: &str = r#"(() => {
  if (window.__mcpPW && window.__mcpPW.version === '1.0.0-rust') {
    return 'already installed';
  }

  const state = {
    consoleLogs: [],
    pendingNetworkRequests: 0
  };

  // --- Console log capture ---
  (function patchConsole() {
    const methods = ['log', 'warn', 'error', 'info', 'debug'];
    for (const method of methods) {
      const original = console[method];
      console[method] = function (...args) {
        try {
          const entry = {
            level: method,
            timestamp: Date.now(),
            args: args.map(a => {
              try { return typeof a === 'object' ? JSON.stringify(a) : String(a); } catch { return String(a); }
            })
          };
          state.consoleLogs.push(entry);
          if (state.consoleLogs.length > 500) { state.consoleLogs.shift(); }
        } catch {}
        original.apply(console, args);
      };
    }
  })();

  // --- Network idle tracking ---
  (function patchNetwork() {
    const origFetch = window.fetch;
    if (origFetch) {
      window.fetch = async function (...args) {
        state.pendingNetworkRequests++;
        try {
          return await origFetch.apply(this, args);
        } finally {
          state.pendingNetworkRequests = Math.max(0, state.pendingNetworkRequests - 1);
        }
      };
    }
    const origSend = XMLHttpRequest.prototype.send;
    XMLHttpRequest.prototype.send = function () {
      state.pendingNetworkRequests++;
      this.addEventListener('loadend', () => {
        state.pendingNetworkRequests = Math.max(0, state.pendingNetworkRequests - 1);
      }, { once: true });
      origSend.apply(this, arguments);
    };
  })();

  function getReactFiberKey(el) {
    if (!el) return null;
    // React 16/17 attach `__reactInternalInstance$`, React 18+ fibers use
    // `__reactFiber$`, and `createRoot` containers only carry
    // `__reactContainer$` — all three mark React-owned elements.
    return Object.keys(el).find(k =>
      k.startsWith('__reactFiber') || k.startsWith('__reactInternalInstance') || k.startsWith('__reactContainer'));
  }

  function getFiber(el) {
    if (!el) return null;
    const key = getReactFiberKey(el);
    if (!key) return null;
    return el[key];
  }

  // Locate the closest React fiber at or below `root`. Host elements inside
  // a React tree carry their own fiber keys, but a `createRoot` container
  // (or an arbitrary ancestor such as document.body) does not necessarily —
  // without this descent the tree-dump queries starting above the React root
  // always came back null.
  function findFiberInSubtree(root, maxDepth) {
    if (!root) return null;
    const direct = getFiber(root);
    if (direct) return direct;
    const queue = [{ el: root, depth: 0 }];
    while (queue.length) {
      const item = queue.shift();
      if (item.depth >= maxDepth) break;
      const children = item.el.children || [];
      for (let i = 0; i < children.length; i++) {
        const fiber = getFiber(children[i]);
        if (fiber) return fiber;
        queue.push({ el: children[i], depth: item.depth + 1 });
      }
    }
    return null;
  }

  function describeFiber(fiber, depth, maxDepth) {
    if (!fiber || depth > maxDepth) return null;
    const type = fiber.type;
    let typeName = 'unknown';
    if (typeof type === 'string') typeName = type;
    else if (type) typeName = String(type.displayName || type.name || 'anonymous');

    const node = {
      type: typeName,
      props: fiber.memoizedProps ? Object.assign({}, fiber.memoizedProps) : null,
      state: fiber.memoizedState ? String(fiber.memoizedState) : null,
      children: []
    };
    let child = fiber.child;
    while (child && depth < maxDepth) {
      const described = describeFiber(child, depth + 1, maxDepth);
      if (described) node.children.push(described);
      child = child.sibling;
    }
    return node;
  }

  function elementInfo(el) {
    if (!el) return null;
    const rect = el.getBoundingClientRect();
    return {
      tag: el.tagName.toLowerCase(),
      id: el.id || null,
      className: typeof el.className === 'string' ? el.className : null,
      text: (el.textContent || '').trim().slice(0, 200),
      ariaLabel: el.getAttribute('aria-label') || null,
      role: el.getAttribute('role') || null,
      href: el.href || null,
      type: el.getAttribute('type') || null,
      value: el.value || null,
      bounds: { x: rect.x, y: rect.y, width: rect.width, height: rect.height },
      visible: !!(rect.width && rect.height)
    };
  }

  window.__mcpPW = {
    version: '1.0.0-rust',
    state: state,

    querySelector: (selector) => elementInfo(document.querySelector(selector)),
    querySelectorAll: (selector) =>
      Array.from(document.querySelectorAll(selector)).map(elementInfo),
    getText: (selector) => {
      const el = document.querySelector(selector);
      return el ? (el.textContent || '').trim() : null;
    },
    getReactFiberKey: (selector) => {
      const el = document.querySelector(selector);
      return getReactFiberKey(el);
    },
    getReactTree: (selector, maxDepth) => {
      const el = document.querySelector(selector);
      const fiber = findFiberInSubtree(el, 3);
      if (!fiber) return null;
      return describeFiber(fiber, 0, maxDepth || 5);
    },
    dumpReactTree: (selector, maxDepth) => {
      const root = selector ? document.querySelector(selector) : document.body;
      const fiber = findFiberInSubtree(root, 4);
      if (!fiber) return null;
      return describeFiber(fiber, 0, maxDepth || 8);
    },
    findInteractive: () => {
      const sel = 'a, button, input, select, textarea, [role="button"], [role="link"], [role="checkbox"], [role="radio"], [role="tab"], [onclick], [tabindex]';
      return Array.from(document.querySelectorAll(sel))
        .filter(el => {
          const r = el.getBoundingClientRect();
          return r.width > 0 && r.height > 0;
        })
        .map(el => {
          const info = elementInfo(el);
          if (!info) return null;
          info.selector = info.id ? '#' + info.id :
            (info.className ? info.tag + '.' + info.className.split(' ')[0] : info.tag);
          return info;
        })
        .filter(Boolean);
    },
    reactClick: (selector) => {
      const el = document.querySelector(selector);
      if (!el) return false;
      const fiber = getFiber(el);
      if (!fiber) { el.click(); return true; }
      // Try to find an onClick handler in the fiber props chain
      let f = fiber;
      for (let i = 0; i < 10 && f; i++) {
        const props = f.memoizedProps;
        if (props && typeof props.onClick === 'function') {
          props.onClick({ type: 'click', target: el, currentTarget: el, preventDefault: () => {}, stopPropagation: () => {}, nativeEvent: new MouseEvent('click') });
          return true;
        }
        f = f.return;
      }
      el.click();
      return true;
    },
    reactSetInput: (selector, value) => {
      const el = document.querySelector(selector);
      if (!el) return false;
      const fiber = getFiber(el);
      // Set the native value using the native setter to bypass React's value tracker
      const proto = el.tagName === 'TEXTAREA' ? HTMLTextAreaElement.prototype : HTMLInputElement.prototype;
      const setter = Object.getOwnPropertyDescriptor(proto, 'value').set;
      setter.call(el, value);
      // Dispatch input event so React picks up the change
      el.dispatchEvent(new Event('input', { bubbles: true }));
      el.dispatchEvent(new Event('change', { bubbles: true }));
      return true;
    },
    selectReactComponent: (selector) => {
      const el = document.querySelector(selector);
      const fiber = findFiberInSubtree(el, 3);
      if (!fiber) return null;
      return describeFiber(fiber, 0, 3);
    },
    setValue: (selector, value) => {
      const el = document.querySelector(selector);
      if (!el) return false;
      el.value = value;
      return true;
    },
    scrollIntoView: (selector) => {
      const el = document.querySelector(selector);
      if (!el) return false;
      el.scrollIntoView({ behavior: 'smooth', block: 'center' });
      return true;
    },
    getConsoleLogs: () => state.consoleLogs.slice(),
    clearConsoleLogs: () => { state.consoleLogs = []; return true; },
    getPendingNetworkRequests: () => state.pendingNetworkRequests,
    getReactCommitCounter: () => state.commitCounter || 0
  };

  // Track React commits via MutationObserver as a proxy for re-renders
  try {
    const observer = new MutationObserver(() => { state.commitCounter = (state.commitCounter || 0) + 1; });
    observer.observe(document.body, { childList: true, subtree: true, attributes: true, characterData: true });
  } catch {}

  return 'payload installed';
})();
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn payload_constants_are_well_formed() {
        assert_eq!(PAYLOAD_VERSION, "1.0.0-rust");
        assert!(PAYLOAD_JS.contains("__mcpPW"));
        assert!(PAYLOAD_JS.contains(PAYLOAD_VERSION));
        assert!(PAYLOAD_JS.contains("getPendingNetworkRequests"));
    }
}
