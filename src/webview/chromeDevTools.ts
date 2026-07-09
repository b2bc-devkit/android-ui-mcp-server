/**
 * Chrome DevTools Protocol Bridge for WebView inspection
 *
 * Enables inspection and automation of WebView content using Chrome DevTools
 * Protocol via ADB port forwarding. Works transparently over both USB and Wi-Fi
 * ADB by dynamically allocating a free local port for each CDP session.
 */

import net from 'node:net';
import WebSocket from 'ws';
import { type AdbClient, type AdbResult, getAdbClient } from '../adb/adbClient.js';

const DEVTOOLS_REMOTE_RE = /@?([a-zA-Z0-9_.]+)_devtools_remote(?:_(\d+))?/;
const WHITESPACE_SPLIT_RE = /\s+/;
const CSP_EVAL_BLOCKED_RE = /Content.Security.Policy|unsafe-eval|EvalError/i;

/** Information about a debuggable WebView discovered on the device. */
export interface WebViewInfo {
  /** Package name of the app hosting the WebView. */
  packageName: string;
  /** Abstract socket name (e.g. `com.example_devtools_remote`). */
  socketName: string;
  /** Process id of the WebView host, or 0 if unknown. */
  pid: number;
  /** Optional page title (populated after connecting). */
  title?: string;
  /** Optional page URL (populated after connecting). */
  url?: string;
}

/** A DOM element as returned by the Chrome DevTools Protocol. */
export interface WebViewElement {
  nodeId: number;
  nodeName: string;
  nodeType: number;
  nodeValue?: string;
  attributes?: Record<string, string>;
  /** Bounding box in CSS pixels relative to the page. */
  boundingBox?: {
    x: number;
    y: number;
    width: number;
    height: number;
  };
  children?: WebViewElement[];
}

/** Response to a CDP command (has an `id` matching the request). */
interface CDPResponse {
  id: number;
  result?: unknown;
  error?: { code: number; message: string };
}

/** Unsolicited CDP event (no `id`). */
interface CDPEvent {
  method: string;
  params?: unknown;
}

/** Find a free local TCP port, scanning a preferred range then falling back to OS allocation. */
async function findFreePort(rangeStart = 9200, rangeEnd = 9299): Promise<number> {
  const isPortFree = (port: number): Promise<boolean> =>
    new Promise((resolve) => {
      const server = net.createServer();
      server.once('error', () => resolve(false));
      server.listen(port, '127.0.0.1', () => server.close(() => resolve(true)));
    });

  for (let port = rangeStart; port <= rangeEnd; port++) {
    // biome-ignore lint/performance/noAwaitInLoops: sequential port scan returns first free port
    if (await isPortFree(port)) return port;
  }

  // OS-assigned ephemeral port
  return new Promise((resolve, reject) => {
    const server = net.createServer();
    server.once('error', reject);
    server.listen(0, '127.0.0.1', () => {
      const addr = server.address() as net.AddressInfo;
      server.close(() => resolve(addr.port));
    });
  });
}

/**
 * Chrome DevTools Protocol client for WebView automation.
 *
 * Connects to an Android WebView via ADB port-forwarding and a WebSocket,
 * enabling DOM inspection, CSS selector queries, JavaScript evaluation,
 * screenshots, navigation, and console log capture.
 */
export class ChromeDevToolsBridge {
  private adb: AdbClient;
  private ws: WebSocket | null = null;
  private messageId = 0;
  private pendingMessages: Map<
    number,
    {
      resolve: (value: unknown) => void;
      reject: (error: Error) => void;
    }
  > = new Map();
  /** Dynamically allocated port for the active CDP session; 0 when not forwarded. */
  private localPort: number = 0;
  private connected: boolean = false;
  private connectedPackageName: string | null = null;
  private connectedSocketName: string | null = null;
  private lastConnectError: string | null = null;
  private consoleLogBuffer: Array<{ level: string; text: string; timestamp: number }> = [];
  private connectedPageUrl: string | null = null;
  private connectedPageTitle: string | null = null;

  /**
   * Creates a new ChromeDevToolsBridge.
   * @param adb - Optional AdbClient instance (defaults to the singleton).
   */
  constructor(adb?: AdbClient) {
    this.adb = adb || getAdbClient();
  }

  /**
   * Lists all WebViews available for debugging on the connected device.
   * @returns Array of discovered WebView info objects.
   */
  // biome-ignore lint/complexity/noExcessiveCognitiveComplexity: webview discovery via /proc/net/unix parsing with fallback methods
  async listWebViews(): Promise<WebViewInfo[]> {
    const result = await this.adb.shell('cat /proc/net/unix | grep webview');
    const webviews: WebViewInfo[] = [];

    if (!result.success || !result.output) {
      // Try alternative method for newer Android
      const altResult = await this.adb.shell('cat /proc/net/unix | grep devtools');
      if (!altResult.success || !altResult.output) {
        return webviews;
      }
      result.output = altResult.output;
    }

    const lines = result.output.split('\n');
    for (const line of lines) {
      const match = line.match(DEVTOOLS_REMOTE_RE);
      if (match) {
        let packageName = match[1];
        const pid = match[2] ? parseInt(match[2], 10) : 0;

        // When PID is present and the extracted name has no dots (e.g. "webview"),
        // resolve the real package name from /proc/<pid>/cmdline so that callers
        // can match by package name reliably.
        if (pid > 0 && !packageName.includes('.')) {
          try {
            // biome-ignore lint/performance/noAwaitInLoops: sequential processing of regex matches
            const cmdResult = await this.adb.shell(
              `cat /proc/${pid}/cmdline 2>/dev/null | tr '\\0' ' '`,
            );
            if (cmdResult.success && cmdResult.output) {
              const resolved = cmdResult.output.trim().split(WHITESPACE_SPLIT_RE)[0];
              if (resolved?.includes('.')) {
                packageName = resolved;
              }
            }
          } catch {
            // Non-critical: leave packageName as-is if cmdline lookup fails
          }
        }

        webviews.push({
          packageName,
          socketName: match[0].replace('@', ''),
          pid,
        });
      }
    }

    // BUG-22: Deduplicate by socketName (same WebView can appear twice in /proc/net/unix)
    const seen = new Set<string>();
    return webviews.filter((wv) => {
      if (seen.has(wv.socketName)) return false;
      seen.add(wv.socketName);
      return true;
    });
  }

  /**
   * Setup port forwarding for WebView debugging.
   *
   * Allocates a free local port dynamically so that multiple devices and
   * parallel sessions never collide on port 9222. The allocated port is stored
   * in `this.localPort` and released in `disconnect()`.
   */
  async setupPortForward(socketName: string): Promise<boolean> {
    try {
      // Clean up any previous forward for the port we last used
      if (this.localPort > 0) {
        try {
          await this.runAdbCommand(['forward', '--remove', `tcp:${this.localPort}`], true);
        } catch {
          // Expected when no existing forward is set up
        }
        this.localPort = 0;
      }

      // Dynamically allocate a free local port
      const port = await findFreePort();

      const forwardResult = await this.runAdbCommand(
        ['forward', `tcp:${port}`, `localabstract:${socketName}`],
        true,
      );

      if (!forwardResult.success) {
        this.lastConnectError = `ADB port-forward failed (tcp:${port} -> localabstract:${socketName}). ${forwardResult.error || 'Unknown adb error'}`;
        return false;
      }

      this.localPort = port;
      return true;
    } catch (error: unknown) {
      const err = error as { message?: string };
      this.lastConnectError = `Unexpected error while setting ADB port-forward: ${err.message || 'Unknown error'}`;
      return false;
    }
  }

  /**
   * Run raw ADB command
   */
  private async runAdbCommand(args: string[], requireDevice = false): Promise<AdbResult> {
    return this.adb.hostAdb(args, { requireDevice });
  }

  /**
   * Connect to WebView via Chrome DevTools Protocol
   */
  async connect(webview: WebViewInfo): Promise<boolean> {
    this.lastConnectError = null;
    this.connectedPackageName = null;
    this.connectedSocketName = null;

    if (this.connected) {
      await this.disconnect();
    }

    // Setup port forwarding (dynamic port selection)
    const forwardSuccess = await this.setupPortForward(webview.socketName);
    if (!forwardSuccess) {
      if (!this.lastConnectError) {
        this.lastConnectError = `Failed to setup ADB port-forward for socket '${webview.socketName}'.`;
      }
      console.error(this.lastConnectError);
      return false;
    }

    // Get list of available pages
    try {
      const response = await fetch(`http://localhost:${this.localPort}/json`);
      if (!response.ok) {
        this.lastConnectError = `DevTools endpoint returned HTTP ${response.status} (${response.statusText}). URL: http://localhost:${this.localPort}/json`;
        return false;
      }

      const pages = (await response.json()) as Array<{
        webSocketDebuggerUrl?: string;
        url?: string;
        title?: string;
      }>;

      if (pages.length === 0 || !pages[0].webSocketDebuggerUrl) {
        this.lastConnectError = `No debuggable pages found for package '${webview.packageName}'. The WebView may not be visible yet or debugging may be disabled.`;
        console.error(this.lastConnectError);
        return false;
      }

      // Connect to first page
      const wsUrl = pages[0].webSocketDebuggerUrl;
      this.connectedPageUrl = pages[0].url || null;
      this.connectedPageTitle = pages[0].title || null;

      return new Promise((resolve) => {
        this.ws = new WebSocket(wsUrl);

        this.ws.on('open', async () => {
          this.lastConnectError = null;
          this.connected = true;
          this.connectedPackageName = webview.packageName;
          this.connectedSocketName = webview.socketName;
          // Enable Runtime domain to receive console events
          try {
            await this.sendCommand('Runtime.enable');
          } catch {
            // Non-critical, proceed without unsolicited events
          }
          resolve(true);
        });

        this.ws.on('message', (data) => {
          this.handleMessage(String(data));
        });

        this.ws.on('error', (event: Error) => {
          this.lastConnectError = `WebSocket connection error to '${wsUrl}': ${event.message || 'Unknown WebSocket error'}`;
          console.error(this.lastConnectError);
          this.connected = false;
          this.connectedPackageName = null;
          this.connectedSocketName = null;
          resolve(false);
        });

        this.ws.on('close', () => {
          this.connected = false;
          this.connectedPackageName = null;
          this.connectedSocketName = null;
        });

        // Timeout after 5 seconds
        setTimeout(() => {
          if (!this.connected) {
            if (!this.lastConnectError) {
              this.lastConnectError = `WebSocket connect timeout after 5000ms for '${wsUrl}'.`;
            }
            resolve(false);
          }
        }, 5000);
      });
    } catch (error: unknown) {
      const err = error as { message?: string };
      this.lastConnectError = `Failed to connect to WebView '${webview.packageName}': ${err.message || 'Unknown error'}`;
      console.error('Failed to connect to WebView:', error);
      return false;
    }
  }

  /**
   * Re-connect to the same WebView socket that was last successfully connected.
   * Returns true on success, false if no previous socket is known or re-connect fails.
   */
  async reconnect(): Promise<boolean> {
    const socketName = this.connectedSocketName;
    if (!socketName) {
      return false;
    }

    // Find the WebView with the matching socket
    const webviews = await this.listWebViews();
    const target =
      webviews.find((wv) => wv.socketName === socketName) ??
      webviews.find((wv) => wv.packageName === this.connectedPackageName) ??
      (webviews.length === 1 ? webviews[0] : undefined);

    if (!target) {
      console.error(`[WARN][CDP] reconnect: no WebView found for socket '${socketName}'`);
      return false;
    }

    console.error(
      `[INFO][CDP] auto-reconnecting to '${target.packageName}' (${target.socketName})`,
    );
    return this.connect(target);
  }

  /**
   * Return last connect failure reason (if any)
   */
  getLastConnectError(): string | null {
    return this.lastConnectError;
  }

  /**
   * Handle incoming CDP messages
   */
  private handleMessage(data: string): void {
    try {
      const message = JSON.parse(data) as CDPResponse | CDPEvent;

      if ('id' in message) {
        const pending = this.pendingMessages.get(message.id);
        if (pending) {
          if (message.error) {
            pending.reject(new Error(message.error.message));
          } else {
            pending.resolve(message.result);
          }
          this.pendingMessages.delete(message.id);
        }
      } else if ('method' in message) {
        // Handle CDP events
        if (message.method === 'Runtime.consoleAPICalled') {
          const params = message.params as {
            type: string;
            args: Array<{ type: string; value?: unknown; description?: string }>;
            timestamp: number;
          };
          if (params) {
            const text = (params.args || [])
              .map((a) =>
                a.type === 'string'
                  ? String(a.value ?? '')
                  : a.description || String(a.value ?? ''),
              )
              .join(' ');
            this.consoleLogBuffer.push({
              level: params.type || 'log',
              text,
              timestamp: Math.round(params.timestamp || Date.now()),
            });
            if (this.consoleLogBuffer.length > 1000) {
              this.consoleLogBuffer.shift();
            }
          }
        }
      }
    } catch {
      // Ignore parse errors
    }
  }

  /**
   * Sends a CDP command and awaits its response.
   * @param method - The CDP method name (e.g. `DOM.getDocument`).
   * @param params - Optional parameters object.
   * @returns The result field of the CDP response.
   * @throws Error if not connected or the command times out (30s).
   */
  async sendCommand<T = unknown>(method: string, params?: Record<string, unknown>): Promise<T> {
    if (!this.ws || !this.connected) {
      throw new Error('Not connected to WebView');
    }

    const id = ++this.messageId;
    const message = JSON.stringify({ id, method, params });

    return new Promise((resolve, reject) => {
      this.pendingMessages.set(id, {
        resolve: resolve as (value: unknown) => void,
        reject,
      });

      this.ws?.send(message);

      // Timeout after 30 seconds
      setTimeout(() => {
        if (this.pendingMessages.has(id)) {
          this.pendingMessages.delete(id);
          reject(new Error('Command timeout'));
        }
      }, 30000);
    });
  }

  /**
   * Gets the full DOM document of the WebView.
   * @returns The root {@link WebViewElement}, or `null` on failure.
   */
  async getDocument(): Promise<WebViewElement | null> {
    try {
      const result = await this.sendCommand<{ root: WebViewElement }>('DOM.getDocument', {
        depth: -1,
        pierce: true,
      });
      return result.root;
    } catch {
      return null;
    }
  }

  /**
   * Finds elements by CSS selector in the WebView.
   * @param selector - CSS selector string.
   * @returns Array of matching node IDs (empty on failure).
   */
  async querySelectorAll(selector: string): Promise<number[]> {
    try {
      const doc = await this.getDocument();
      if (!doc) return [];

      const result = await this.sendCommand<{ nodeIds: number[] }>('DOM.querySelectorAll', {
        nodeId: doc.nodeId,
        selector,
      });

      return result.nodeIds || [];
    } catch {
      return [];
    }
  }

  /**
   * Gets the bounding box for a DOM node by its CDP node ID.
   * @param nodeId - The CDP node ID.
   * @returns Bounding box `{ x, y, width, height }`, or `null` on failure.
   */
  async getNodeBounds(
    nodeId: number,
  ): Promise<{ x: number; y: number; width: number; height: number } | null> {
    try {
      const result = await this.sendCommand<{ model: { content: number[] } }>('DOM.getBoxModel', {
        nodeId,
      });

      if (result.model?.content) {
        const [x1, y1, x2, , , y3] = result.model.content;
        return {
          x: x1,
          y: y1,
          width: x2 - x1,
          height: y3 - y1,
        };
      }

      return null;
    } catch {
      return null;
    }
  }

  /**
   * Clicks an element in the WebView by CSS selector (dispatches mouse events via CDP).
   * @param selector - CSS selector string.
   * @returns `true` if the click was dispatched, `false` otherwise.
   */
  async clickElement(selector: string): Promise<boolean> {
    try {
      const nodeIds = await this.querySelectorAll(selector);
      if (nodeIds.length === 0) return false;

      const bounds = await this.getNodeBounds(nodeIds[0]);
      if (!bounds) return false;

      const centerX = bounds.x + bounds.width / 2;
      const centerY = bounds.y + bounds.height / 2;

      // Dispatch mouse events
      await this.sendCommand('Input.dispatchMouseEvent', {
        type: 'mousePressed',
        x: centerX,
        y: centerY,
        button: 'left',
        clickCount: 1,
      });

      await this.sendCommand('Input.dispatchMouseEvent', {
        type: 'mouseReleased',
        x: centerX,
        y: centerY,
        button: 'left',
        clickCount: 1,
      });

      return true;
    } catch {
      return false;
    }
  }

  /**
   * Types text into the currently focused element in the WebView.
   * @param text - The text to type character by character.
   * @returns `true` on success, `false` on failure.
   */
  async typeText(text: string): Promise<boolean> {
    try {
      for (const char of text) {
        // biome-ignore lint/performance/noAwaitInLoops: sequential key events required for typing
        await this.sendCommand('Input.dispatchKeyEvent', {
          type: 'char',
          text: char,
        });
      }
      return true;
    } catch {
      return false;
    }
  }

  /**
   * Evaluates a JavaScript expression in the WebView.
   * @param expression - JavaScript code to evaluate.
   * @returns The evaluation result value, or `null` on failure.
   */
  async evaluate<T = unknown>(expression: string): Promise<T | null> {
    try {
      const result = await this.sendCommand<{ result: { value: T } }>('Runtime.evaluate', {
        expression,
        returnByValue: true,
      });
      return result.result?.value ?? null;
    } catch (e) {
      console.error('[CDP] evaluate error:', e);
      return null;
    }
  }

  /**
   * Takes a PNG screenshot of the WebView content.
   * @returns Base64-encoded PNG data, or `null` on failure.
   */
  async captureScreenshot(): Promise<string | null> {
    try {
      const result = await this.sendCommand<{ data: string }>('Page.captureScreenshot', {
        format: 'png',
      });
      return result.data || null;
    } catch {
      return null;
    }
  }

  /**
   * Gets all text content from the WebView body.
   * @returns The `innerText` of the page body, or empty string on failure.
   */
  async getAllText(): Promise<string> {
    return (await this.evaluate<string>('document.body.innerText')) || '';
  }

  /**
   * Finds elements containing specific text via XPath.
   * @param text - The text to search for.
   * @returns Array of `{ selector, bounds }` for each matching element.
   */
  async findByText(
    text: string,
  ): Promise<
    Array<{ selector: string; bounds: { x: number; y: number; width: number; height: number } }>
  > {
    const results: Array<{
      selector: string;
      bounds: { x: number; y: number; width: number; height: number };
    }> = [];

    try {
      // Use XPath to find text nodes
      const script = `
        (function() {
          const results = [];
          const xpath = "//text()[contains(., '${text.replace(/'/g, "\\'")}')]/..";
          const iterator = document.evaluate(xpath, document, null, XPathResult.ORDERED_NODE_SNAPSHOT_TYPE, null);
          
          for (let i = 0; i < iterator.snapshotLength; i++) {
            const element = iterator.snapshotItem(i);
            const rect = element.getBoundingClientRect();
            results.push({
              tagName: element.tagName,
              id: element.id,
              className: element.className,
              x: rect.x,
              y: rect.y,
              width: rect.width,
              height: rect.height
            });
          }
          
          return results;
        })()
      `;

      const elements =
        await this.evaluate<
          Array<{
            tagName: string;
            id: string;
            className: string;
            x: number;
            y: number;
            width: number;
            height: number;
          }>
        >(script);

      if (elements) {
        for (const el of elements) {
          let selector = el.tagName.toLowerCase();
          if (el.id) {
            selector = `#${el.id}`;
          } else if (el.className) {
            selector = `${selector}.${el.className.split(' ').join('.')}`;
          }

          results.push({
            selector,
            bounds: {
              x: el.x,
              y: el.y,
              width: el.width,
              height: el.height,
            },
          });
        }
      }
    } catch {
      // Ignore errors
    }

    return results;
  }

  /**
   * Gets the full HTML source of the WebView page.
   * @returns The `outerHTML` of `documentElement`, or `null` on failure.
   */
  async getPageSource(): Promise<string | null> {
    try {
      const result = await this.evaluate<string>('document.documentElement.outerHTML');
      return result;
    } catch {
      return null;
    }
  }

  /**
   * Navigates the WebView to a URL.
   * @param url - The URL to navigate to.
   * @returns `true` on success, `false` on failure.
   */
  async navigate(url: string): Promise<boolean> {
    try {
      await this.sendCommand('Page.navigate', { url });
      return true;
    } catch {
      return false;
    }
  }

  /**
   * Returns captured console log entries from the WebView.
   * @param limit - Maximum number of entries to return (default 100).
   * @returns Array of `{ level, text, timestamp }` entries.
   */
  getConsoleLogs(limit: number = 100): Array<{ level: string; text: string; timestamp: number }> {
    return this.consoleLogBuffer.slice(-limit);
  }

  /**
   * Clears the console log buffer.
   */
  clearConsoleLogs(): void {
    this.consoleLogBuffer = [];
  }

  /**
   * Disconnect from WebView and release the ADB port forward.
   */
  async disconnect(): Promise<void> {
    // Cancel all pending CDP requests
    for (const pending of this.pendingMessages.values()) {
      pending.reject(new Error('WebView disconnected'));
    }
    this.pendingMessages.clear();

    if (this.ws) {
      this.ws.removeAllListeners();
      this.ws.close();
      this.ws = null;
    }
    this.connected = false;
    this.connectedPackageName = null;
    this.connectedSocketName = null;
    this.connectedPageUrl = null;
    this.connectedPageTitle = null;

    // Release port forwarding
    if (this.localPort > 0) {
      try {
        await this.runAdbCommand(['forward', '--remove', `tcp:${this.localPort}`], true);
      } catch {
        // Best-effort; ignore if device is gone
      }
      this.localPort = 0;
    }
  }

  /**
   * Detect whether the connected WebView has CSP that blocks JavaScript eval.
   * Uses Runtime.evaluate with new Function() — if CSP blocks unsafe-eval, the
   * CDP response will contain exceptionDetails with a CSP error description.
   */
  async detectCspBlocking(): Promise<{ blocked: boolean; directive?: string }> {
    if (!this.connected) return { blocked: false };

    try {
      const cdpResult = await this.sendCommand<{
        result: { type?: string; subtype?: string; description?: string };
        exceptionDetails?: {
          text?: string;
          exception?: { description?: string };
        };
      }>('Runtime.evaluate', {
        expression: 'new Function("return 1")()',
        returnByValue: false,
      });

      if (cdpResult.exceptionDetails) {
        const desc =
          cdpResult.exceptionDetails.exception?.description ||
          cdpResult.exceptionDetails.text ||
          '';
        if (CSP_EVAL_BLOCKED_RE.test(desc)) {
          return { blocked: true, directive: desc.slice(0, 400) };
        }
      }
    } catch {
      // Not connected or command failed — cannot determine CSP state
    }

    return { blocked: false };
  }

  /**
   * Get current page URL and title without relying on JavaScript eval.
   * Uses Page.getNavigationHistory (a CDP domain command, not subject to CSP).
   * Falls back to the URL/title captured during connect().
   */
  async getPageInfo(): Promise<{ url: string | null; title: string | null; cspBlocking: boolean }> {
    let url: string | null = this.connectedPageUrl;
    let title: string | null = this.connectedPageTitle;

    if (this.connected) {
      try {
        const history = await this.sendCommand<{
          currentIndex: number;
          entries: Array<{ url: string; title: string }>;
        }>('Page.getNavigationHistory');
        const current = history.entries[history.currentIndex];
        if (current) {
          url = current.url;
          title = current.title;
        }
      } catch {
        // Fall back to stored info from connect()
      }
    }

    const cspInfo = await this.detectCspBlocking();
    return { url, title, cspBlocking: cspInfo.blocked };
  }

  /**
   * Checks whether the bridge is currently connected to a WebView.
   * @returns `true` if connected.
   */
  isConnected(): boolean {
    return this.connected;
  }

  /**
   * Returns the package name of the currently connected WebView, or `null`.
   * @returns The connected package name, or `null`.
   */
  getConnectedPackageName(): string | null {
    return this.connectedPackageName;
  }
}

// Singleton instance
let chromeDevToolsBridgeInstance: ChromeDevToolsBridge | null = null;

/**
 * Returns the singleton ChromeDevToolsBridge instance.
 * @returns The shared ChromeDevToolsBridge.
 */
export function getChromeDevToolsBridge(): ChromeDevToolsBridge {
  if (!chromeDevToolsBridgeInstance) {
    chromeDevToolsBridgeInstance = new ChromeDevToolsBridge();
  }
  return chromeDevToolsBridgeInstance;
}
