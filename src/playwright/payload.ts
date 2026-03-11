export const PLAYWRIGHT_WEBVIEW_PAYLOAD_VERSION = '1.1.0';

export const PLAYWRIGHT_WEBVIEW_PAYLOAD = `(() => {
  if (window.__MCP_PW_RPC && window.__MCP_PW_RPC.version === '${PLAYWRIGHT_WEBVIEW_PAYLOAD_VERSION}') {
    return;
  }

  const state = {
    commitCounter: 0,
    lastCommitTime: 0,
    lastMutationTime: 0,
    consoleLogs: [],
    pendingNetworkRequests: 0
  };

  // Console log capture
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

  // Network idle tracking
  (function patchNetwork() {
    const origFetch = window.fetch;
    window.fetch = async function (...args) {
      state.pendingNetworkRequests++;
      try {
        return await origFetch.apply(this, args);
      } finally {
        state.pendingNetworkRequests = Math.max(0, state.pendingNetworkRequests - 1);
      }
    };
    const origOpen = XMLHttpRequest.prototype.open;
    const origSend = XMLHttpRequest.prototype.send;
    XMLHttpRequest.prototype.send = function () {
      state.pendingNetworkRequests++;
      this.addEventListener('loadend', () => {
        state.pendingNetworkRequests = Math.max(0, state.pendingNetworkRequests - 1);
      }, { once: true });
      origSend.apply(this, arguments);
    };
    XMLHttpRequest.prototype.open = origOpen;
  })();

  const rpc = {
    version: '${PLAYWRIGHT_WEBVIEW_PAYLOAD_VERSION}',
    methods: {},
    responses: new Map(),
    addMethod(name, fn) {
      this.methods[name] = fn;
    },
    async handleRequest(request) {
      const response = { jsonrpc: '2.0', id: request.id };
      try {
        if (!request || !request.method || !this.methods[request.method]) {
          throw new Error('Method not found');
        }
        const result = await this.methods[request.method](request.params || {});
        response.result = result;
      } catch (error) {
        const message = error && error.message ? error.message : String(error);
        response.error = { message };
      }
      this.responses.set(request.id, response);
      try {
        if (window.MCPAndroid && typeof window.MCPAndroid.onMessage === 'function') {
          window.MCPAndroid.onMessage(JSON.stringify(response));
        }
      } catch {
      }
      return response;
    },
    getResponse(id) {
      if (!this.responses.has(id)) {
        return null;
      }
      const response = this.responses.get(id);
      this.responses.delete(id);
      return response || null;
    }
  };

  window.__MCP_PW_RPC = rpc;

  if (!window.MCPAndroid) {
    window.MCPAndroid = {};
  }
  if (typeof window.MCPAndroid.onMessage !== 'function') {
    window.MCPAndroid.onMessage = function (message) {
      if (!window.__MCP_ANDROID_MESSAGES) {
        window.__MCP_ANDROID_MESSAGES = [];
      }
      window.__MCP_ANDROID_MESSAGES.push(message);
      window.__MCP_ANDROID_LAST_MESSAGE = message;
    };
  }

  const mutationObserver = new MutationObserver(() => {
    state.lastMutationTime = Date.now();
  });
  mutationObserver.observe(document, { subtree: true, childList: true, attributes: true, characterData: true });

  function installReactHook() {
    const hook = window.__REACT_DEVTOOLS_GLOBAL_HOOK__;
    if (!hook || hook.__MCP_PW_HOOKED) {
      return false;
    }
    hook.__MCP_PW_HOOKED = true;
    const original = hook.onCommitFiberRoot;
    hook.onCommitFiberRoot = function () {
      state.commitCounter += 1;
      state.lastCommitTime = Date.now();
      if (typeof original === 'function') {
        return original.apply(this, arguments);
      }
    };
    return true;
  }

  installReactHook();

  function isVisible(el) {
    if (!el || !(el instanceof Element)) {
      return false;
    }
    const style = window.getComputedStyle(el);
    if (style.display === 'none' || style.visibility === 'hidden' || style.opacity === '0') {
      return false;
    }
    const rect = el.getBoundingClientRect();
    return rect.width > 0 && rect.height > 0;
  }

  function serializeElement(el) {
    if (!el) {
      return null;
    }
    const rect = el.getBoundingClientRect();
    const attrs = {};
    for (const attr of el.attributes || []) {
      attrs[attr.name] = attr.value;
    }
    let className = null;
    try {
      className = typeof el.className === 'string' ? el.className : el.getAttribute('class') || null;
    } catch {
      className = el.getAttribute('class') || null;
    }
    return {
      tagName: el.tagName,
      id: el.id || null,
      className,
      text: el.innerText || '',
      value: el.value !== undefined ? el.value : null,
      attributes: attrs,
      boundingBox: {
        x: rect.x,
        y: rect.y,
        width: rect.width,
        height: rect.height
      }
    };
  }

  function parseSelector(selector) {
    let raw = String(selector || '').trim();
    let nth = null;
    let nthMatch = raw.match(/>>\s*nth\s*=\s*(\d+)$/);
    if (!nthMatch) {
      nthMatch = raw.match(/\bnth\s*=\s*(\d+)$/);
    }
    if (nthMatch) {
      nth = parseInt(nthMatch[1], 10);
      raw = raw.replace(nthMatch[0], '').trim();
    }

    let engine = 'css';
    let body = raw;
    if (raw.startsWith('css=')) {
      engine = 'css';
      body = raw.slice(4);
    } else if (raw.startsWith('text=')) {
      engine = 'text';
      body = raw.slice(5);
    } else if (raw.startsWith('role=')) {
      engine = 'role';
      body = raw.slice(5);
    } else if (raw.startsWith('data-testid=')) {
      engine = 'data-testid';
      body = raw.slice(12);
    } else if (raw.startsWith('react=')) {
      engine = 'react';
      body = raw.slice(6);
    }

    return { engine, body, nth };
  }

  function findByText(text) {
    const query = String(text || '').trim();
    if (!query) {
      return [];
    }
    const elements = Array.from(document.querySelectorAll('*'));
    return elements.filter((el) => {
      const value = (el.innerText || '').trim();
      return value.includes(query);
    });
  }

  function findByRole(role) {
    const query = String(role || '').trim();
    if (!query) {
      return [];
    }
    return Array.from(document.querySelectorAll('[role="' + query + '"]'));
  }

  function findByTestId(testId) {
    const query = String(testId || '').trim();
    if (!query) {
      return [];
    }
    return Array.from(document.querySelectorAll('[data-testid="' + query + '"]'));
  }

  function getReactRenderers() {
    const hook = window.__REACT_DEVTOOLS_GLOBAL_HOOK__;
    if (!hook || !hook.renderers) {
      return [];
    }
    if (typeof hook.renderers.values === 'function') {
      return Array.from(hook.renderers.values());
    }
    return Object.keys(hook.renderers).map((key) => hook.renderers[key]);
  }

  function getFiberFromHostInstance(node) {
    const renderers = getReactRenderers();
    for (const renderer of renderers) {
      if (!renderer) {
        continue;
      }
      if (typeof renderer.findFiberByHostInstance === 'function') {
        const fiber = renderer.findFiberByHostInstance(node);
        if (fiber) {
          return fiber;
        }
      }
    }
    return null;
  }

  function getRootFibers() {
    const hook = window.__REACT_DEVTOOLS_GLOBAL_HOOK__;
    if (!hook || !hook.getFiberRoots) {
      return [];
    }
    const roots = [];
    if (typeof hook.getFiberRoots === 'function') {
      const rendererIds = hook.renderers && typeof hook.renderers.keys === 'function'
        ? Array.from(hook.renderers.keys())
        : [];
      for (const id of rendererIds) {
        const set = hook.getFiberRoots(id);
        if (set && typeof set.forEach === 'function') {
          set.forEach((root) => roots.push(root));
        }
      }
    }
    return roots;
  }

  function getDisplayName(fiber) {
    if (!fiber) {
      return null;
    }
    if (fiber.type) {
      if (typeof fiber.type === 'string') {
        return fiber.type;
      }
      return fiber.type.displayName || fiber.type.name || null;
    }
    return fiber.elementType && (fiber.elementType.displayName || fiber.elementType.name) || null;
  }

  function sanitizeForJson(value, depth, maxDepth, seen) {
    if (value == null) {
      return value;
    }

    const valueType = typeof value;
    if (valueType === 'string') {
      return value.length > 240 ? value.slice(0, 240) + '…' : value;
    }
    if (valueType === 'number' || valueType === 'boolean') {
      return value;
    }
    if (valueType === 'bigint') {
      return String(value);
    }
    if (valueType === 'function') {
      return '[Function]';
    }
    if (valueType === 'symbol') {
      return value.toString();
    }

    if (depth >= maxDepth) {
      if (Array.isArray(value)) {
        return '[Array]';
      }
      return '[Object]';
    }

    if (Array.isArray(value)) {
      const limited = value.slice(0, 20);
      return limited.map((entry) => sanitizeForJson(entry, depth + 1, maxDepth, seen));
    }

    if (valueType === 'object') {
      if (seen.has(value)) {
        return '[Circular]';
      }
      seen.add(value);

      const output = {};
      const entries = Object.entries(value).slice(0, 30);
      for (const [key, entryValue] of entries) {
        if (key === 'children' || key === '_owner' || key === '_store' || key === '__source') {
          continue;
        }
        output[key] = sanitizeForJson(entryValue, depth + 1, maxDepth, seen);
      }
      return output;
    }

    return String(value);
  }

  function sanitizeProps(props) {
    if (!props) {
      return null;
    }
    return sanitizeForJson(props, 0, 3, new WeakSet());
  }

  function collectReactTree(fiber, depth, maxDepth, context) {
    if (!fiber || depth > maxDepth || context.count >= context.maxNodes) {
      if (context.count >= context.maxNodes) {
        context.truncated = true;
      }
      return null;
    }

    context.count += 1;

    const name = getDisplayName(fiber) || 'Anonymous';
    const props = sanitizeProps(fiber.memoizedProps || null);
    const node = {
      name,
      props,
      children: []
    };
    let child = fiber.child;
    while (child) {
      if (context.count >= context.maxNodes) {
        context.truncated = true;
        break;
      }
      const childNode = collectReactTree(child, depth + 1, maxDepth, context);
      if (childNode) {
        node.children.push(childNode);
      }
      child = child.sibling;
    }
    return node;
  }

  function findReactComponents(query) {
    const parsed = String(query || '').trim();
    if (!parsed) {
      return [];
    }
    const match = parsed.match(/^([A-Za-z0-9_.$-]+)(\[(.+)\])?$/);
    const name = match ? match[1] : parsed;
    let propKey = null;
    let propValue = null;
    if (match && match[3]) {
      const [key, value] = match[3].split('=');
      propKey = key;
      propValue = value;
    }
    const roots = getRootFibers();
    const results = [];
    const stack = [...roots];
    while (stack.length) {
      const fiber = stack.pop();
      if (!fiber) {
        continue;
      }
      const displayName = getDisplayName(fiber);
      if (displayName === name) {
        const props = fiber.memoizedProps || {};
        if (!propKey || String(props[propKey]) === String(propValue)) {
          results.push(fiber);
        }
      }
      if (fiber.child) {
        stack.push(fiber.child);
      }
      if (fiber.sibling) {
        stack.push(fiber.sibling);
      }
    }
    return results;
  }

  function findHostNodeFromFiber(fiber) {
    let node = fiber;
    while (node) {
      if (node.stateNode instanceof Element) {
        return node.stateNode;
      }
      node = node.child;
    }
    return null;
  }

  function resolveSelector(selector) {
    const parsed = parseSelector(selector);
    let elements = [];
    if (parsed.engine === 'css') {
      elements = Array.from(document.querySelectorAll(parsed.body));
    } else if (parsed.engine === 'text') {
      elements = findByText(parsed.body);
    } else if (parsed.engine === 'role') {
      elements = findByRole(parsed.body);
    } else if (parsed.engine === 'data-testid') {
      elements = findByTestId(parsed.body);
    } else if (parsed.engine === 'react') {
      const fibers = findReactComponents(parsed.body);
      elements = fibers.map(findHostNodeFromFiber).filter(Boolean);
    }
    if (parsed.nth !== null && elements.length > 0) {
      const index = Math.max(0, Math.min(parsed.nth, elements.length - 1));
      elements = [elements[index]];
    }
    return elements;
  }

  function wait(ms) {
    return new Promise((resolve) => setTimeout(resolve, ms));
  }

  async function waitForStableLayout(el, timeoutMs) {
    const start = Date.now();
    let lastRect = null;
    while (Date.now() - start < timeoutMs) {
      const rect = el.getBoundingClientRect();
      const current = [rect.x, rect.y, rect.width, rect.height].join(':');
      if (current === lastRect) {
        return true;
      }
      lastRect = current;
      await wait(50);
    }
    return false;
  }

  async function waitForSelector(selector, timeoutMs, requireVisible) {
    const start = Date.now();
    while (Date.now() - start < timeoutMs) {
      const elements = resolveSelector(selector);
      if (elements.length > 0) {
        if (!requireVisible) {
          return elements[0];
        }
        const visible = elements.find((el) => isVisible(el));
        if (visible) {
          return visible;
        }
      }
      await wait(100);
    }
    return null;
  }

  async function waitForReactCommit(timeoutMs) {
    const start = Date.now();
    const startCounter = state.commitCounter;
    while (Date.now() - start < timeoutMs) {
      if (state.commitCounter !== startCounter) {
        return true;
      }
      await wait(50);
    }
    return false;
  }

  function dispatchEventSequence(el, events) {
    for (const event of events) {
      el.dispatchEvent(event);
    }
  }

  rpc.addMethod('waitForSelector', async ({ selector, timeout, state: desiredState }) => {
    const timeoutMs = typeof timeout === 'number' ? timeout : 30000;
    const requireVisible = desiredState !== 'attached';
    const el = await waitForSelector(selector, timeoutMs, requireVisible);
    if (!el) {
      return { found: false };
    }
    return { found: true, element: serializeElement(el) };
  });

  rpc.addMethod('querySelector', async ({ selector }) => {
    const elements = resolveSelector(selector);
    if (!elements.length) {
      return { found: false };
    }
    return { found: true, element: serializeElement(elements[0]) };
  });

  rpc.addMethod('querySelectorAll', async ({ selector }) => {
    const elements = resolveSelector(selector);
    return { count: elements.length, elements: elements.map(serializeElement) };
  });

  rpc.addMethod('click', async ({ selector, timeout }) => {
    const timeoutMs = typeof timeout === 'number' ? timeout : 30000;
    const el = await waitForSelector(selector, timeoutMs, true);
    if (!el) {
      throw new Error('Element not found');
    }
    await waitForStableLayout(el, timeoutMs);
    el.focus();
    dispatchEventSequence(el, [
      new MouseEvent('mouseover', { bubbles: true }),
      new MouseEvent('mousemove', { bubbles: true }),
      new MouseEvent('mousedown', { bubbles: true }),
      new MouseEvent('mouseup', { bubbles: true }),
      new MouseEvent('click', { bubbles: true })
    ]);
    if (typeof el.click === 'function') {
      el.click();
    }
    await waitForReactCommit(500);
    return { success: true, element: serializeElement(el) };
  });

  rpc.addMethod('fill', async ({ selector, value, timeout }) => {
    const timeoutMs = typeof timeout === 'number' ? timeout : 30000;
    const el = await waitForSelector(selector, timeoutMs, true);
    if (!el) {
      throw new Error('Element not found');
    }
    // Cap stable-layout check at 3 s to avoid blocking the RPC response
    await waitForStableLayout(el, Math.min(timeoutMs, 3000));
    el.focus();
    const strVal = value == null ? '' : String(value);
    // Handle contenteditable elements with execCommand so editing frameworks pick up the change
    const isContentEditable = (el as HTMLElement).isContentEditable;
    if (isContentEditable) {
      document.execCommand('selectAll', false, undefined);
      document.execCommand('insertText', false, strVal);
    } else {
      // Use native property setter so React synthetic event system picks up the change
      const nativeInputSetter = Object.getOwnPropertyDescriptor(window.HTMLInputElement.prototype, 'value')?.set;
      const nativeTextareaSetter = Object.getOwnPropertyDescriptor(window.HTMLTextAreaElement.prototype, 'value')?.set;
      if (nativeInputSetter && el instanceof HTMLInputElement) {
        nativeInputSetter.call(el, strVal);
      } else if (nativeTextareaSetter && el instanceof HTMLTextAreaElement) {
        nativeTextareaSetter.call(el, strVal);
      } else {
        el.value = strVal;
      }
      dispatchEventSequence(el, [
        new InputEvent('input', { bubbles: true, data: strVal }),
        new Event('change', { bubbles: true })
      ]);
    }
    await waitForReactCommit(500);
    return { success: true, element: serializeElement(el), contentEditable: isContentEditable };
  });

  rpc.addMethod('setValue', async ({ selector, value, timeout }) => {
    const timeoutMs = typeof timeout === 'number' ? timeout : 30000;
    const el = await waitForSelector(selector, timeoutMs, true);
    if (!el) {
      throw new Error('Element not found');
    }
    const strVal = value == null ? '' : String(value);
    const isContentEditable = (el as HTMLElement).isContentEditable;
    if (isContentEditable) {
      el.focus();
      document.execCommand('selectAll', false, undefined);
      document.execCommand('insertText', false, strVal);
    } else {
      el.value = strVal;
      dispatchEventSequence(el, [
        new InputEvent('input', { bubbles: true }),
        new Event('change', { bubbles: true })
      ]);
    }
    await waitForReactCommit(500);
    return { success: true, element: serializeElement(el), contentEditable: isContentEditable };
  });

  rpc.addMethod('press', async ({ selector, key, timeout }) => {
    const timeoutMs = typeof timeout === 'number' ? timeout : 30000;
    const el = selector ? await waitForSelector(selector, timeoutMs, true) : document.activeElement;
    if (!el) {
      throw new Error('Element not found');
    }
    el.focus();
    const code = String(key || 'Enter');
    const events = [
      new KeyboardEvent('keydown', { bubbles: true, key: code }),
      new KeyboardEvent('keypress', { bubbles: true, key: code }),
      new KeyboardEvent('keyup', { bubbles: true, key: code })
    ];
    dispatchEventSequence(el, events);
    await waitForReactCommit(500);
    return { success: true, element: serializeElement(el) };
  });

  rpc.addMethod('evaluate', async ({ expression }) => {
    const fn = Function('return (' + expression + ')');
    const result = fn();
    return { value: result };
  });

  rpc.addMethod('getText', async ({ selector }) => {
    const el = await waitForSelector(selector, 10000, false);
    if (!el) {
      return { found: false, text: '' };
    }
    return { found: true, text: el.innerText || '' };
  });

  rpc.addMethod('getReactTree', async ({ maxDepth }) => {
    const roots = getRootFibers();
    const requestedDepth = typeof maxDepth === 'number' ? maxDepth : 10;
    const depth = Math.max(0, Math.min(20, requestedDepth));
    const context = {
      count: 0,
      maxNodes: 1200,
      truncated: false
    };

    const trees = [];
    for (const root of roots) {
      if (context.count >= context.maxNodes) {
        context.truncated = true;
        break;
      }
      const tree = collectReactTree(root.current || root, 0, depth, context);
      if (tree) {
        trees.push(tree);
      }
    }

    return {
      roots: trees,
      meta: {
        nodeCount: context.count,
        maxNodes: context.maxNodes,
        maxDepth: depth,
        truncated: context.truncated
      }
    };
  });

  rpc.addMethod('selectReactComponent', async ({ query }) => {
    const fibers = findReactComponents(query);
    const elements = fibers.map(findHostNodeFromFiber).filter(Boolean);
    if (!elements.length) {
      return { found: false };
    }
    return { found: true, element: serializeElement(elements[0]) };
  });

  rpc.addMethod('waitForReactUpdate', async ({ timeout }) => {
    const timeoutMs = typeof timeout === 'number' ? timeout : 30000;
    const committed = await waitForReactCommit(timeoutMs);
    return { committed };
  });

  rpc.addMethod('getPageSource', async () => {
    return { source: document.documentElement.outerHTML };
  });

  rpc.addMethod('navigate', async ({ url }) => {
    if (!url) throw new Error('URL is required');
    window.location.href = String(url);
    return { success: true, url: String(url) };
  });

  rpc.addMethod('getConsoleLogs', async ({ lines }) => {
    const limit = typeof lines === 'number' ? lines : 100;
    const entries = state.consoleLogs.slice(-limit);
    return { count: entries.length, logs: entries };
  });

  rpc.addMethod('clearConsoleLogs', async () => {
    state.consoleLogs = [];
    return { success: true };
  });

  rpc.addMethod('waitForNetworkIdle', async ({ timeout, idleTime }) => {
    const timeoutMs = typeof timeout === 'number' ? timeout : 30000;
    const idleMs = typeof idleTime === 'number' ? idleTime : 500;
    const start = Date.now();
    let idleStart = null;
    while (Date.now() - start < timeoutMs) {
      if (state.pendingNetworkRequests <= 0) {
        if (idleStart === null) {
          idleStart = Date.now();
        } else if (Date.now() - idleStart >= idleMs) {
          return { success: true, elapsed: Date.now() - start };
        }
      } else {
        idleStart = null;
      }
      await wait(100);
    }
    throw new Error('Network did not reach idle state within timeout');
  });
})();`;
