/**
 * Chrome DevTools Protocol Bridge for WebView inspection
 *
 * Enables inspection and automation of WebView content using Chrome DevTools
 * Protocol via ADB port forwarding. Works transparently over both USB and Wi-Fi
 * ADB by dynamically allocating a free local port for each CDP session.
 */

import net from 'net';
import WebSocket from 'ws';
import { getAdbClient, AdbClient, AdbResult } from '../adb/adbClient.js';

export interface WebViewInfo {
  packageName: string;
  socketName: string;
  pid: number;
  title?: string;
  url?: string;
}

export interface WebViewElement {
  nodeId: number;
  nodeName: string;
  nodeType: number;
  nodeValue?: string;
  attributes?: Record<string, string>;
  boundingBox?: {
    x: number;
    y: number;
    width: number;
    height: number;
  };
  children?: WebViewElement[];
}

export interface CDPResponse {
  id: number;
  result?: unknown;
  error?: { code: number; message: string };
}

export interface CDPEvent {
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
 * Chrome DevTools Protocol client for WebView automation
 */
export class ChromeDevToolsBridge {
  private adb: AdbClient;
  private ws: WebSocket | null = null;
  private messageId = 0;
  private pendingMessages: Map<number, {
    resolve: (value: unknown) => void;
    reject: (error: Error) => void;
  }> = new Map();
  /** Dynamically allocated port for the active CDP session; 0 when not forwarded. */
  private localPort: number = 0;
  private connected: boolean = false;
  private connectedPackageName: string | null = null;
  private connectedSocketName: string | null = null;
  private lastConnectError: string | null = null;
  private consoleLogBuffer: Array<{ level: string; text: string; timestamp: number }> = [];
  private connectedPageUrl: string | null = null;
  private connectedPageTitle: string | null = null;

  constructor(adb?: AdbClient) {
    this.adb = adb || getAdbClient();
  }

  /**
   * List all WebViews available for debugging
   */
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
      const match = line.match(/@?([a-zA-Z0-9_.]+)_devtools_remote(?:_(\d+))?/);
      if (match) {
        let packageName = match[1];
        const pid = match[2] ? parseInt(match[2], 10) : 0;

        // When PID is present and the extracted name has no dots (e.g. "webview"),
        // resolve the real package name from /proc/<pid>/cmdline so that callers
        // can match by package name reliably.
        if (pid > 0 && !packageName.includes('.')) {
          try {
            const cmdResult = await this.adb.shell(
              `cat /proc/${pid}/cmdline 2>/dev/null | tr '\\0' ' '`
            );
            if (cmdResult.success && cmdResult.output) {
              const resolved = cmdResult.output.trim().split(/\s+/)[0];
              if (resolved && resolved.includes('.')) {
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
          pid
        });
      }
    }

    // BUG-22: Deduplicate by socketName (same WebView can appear twice in /proc/net/unix)
    const seen = new Set<string>();
    return webviews.filter(wv => {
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

      const forwardResult = await this.runAdbCommand([
        'forward',
        `tcp:${port}`,
        `localabstract:${socketName}`
      ], true);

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

      const pages = await response.json() as Array<{ webSocketDebuggerUrl?: string; url?: string; title?: string }>;
      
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
    const target = webviews.find((wv) => wv.socketName === socketName)
      ?? webviews.find((wv) => wv.packageName === this.connectedPackageName)
      ?? (webviews.length === 1 ? webviews[0] : undefined);

    if (!target) {
      console.error(`[WARN][CDP] reconnect: no WebView found for socket '${socketName}'`);
      return false;
    }

    console.error(`[INFO][CDP] auto-reconnecting to '${target.packageName}' (${target.socketName})`);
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
            const text = (params.args || []).map(a =>
              a.type === 'string' ? String(a.value ?? '') : (a.description || String(a.value ?? ''))
            ).join(' ');
            this.consoleLogBuffer.push({
              level: params.type || 'log',
              text,
              timestamp: Math.round(params.timestamp || Date.now())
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
   * Send a CDP command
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
        reject
      });
      
      this.ws!.send(message);
      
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
   * Get DOM document for WebView
   */
  async getDocument(): Promise<WebViewElement | null> {
    try {
      const result = await this.sendCommand<{ root: WebViewElement }>('DOM.getDocument', {
        depth: -1,
        pierce: true
      });
      return result.root;
    } catch {
      return null;
    }
  }

  /**
   * Find elements by CSS selector in WebView
   */
  async querySelectorAll(selector: string): Promise<number[]> {
    try {
      const doc = await this.getDocument();
      if (!doc) return [];
      
      const result = await this.sendCommand<{ nodeIds: number[] }>('DOM.querySelectorAll', {
        nodeId: doc.nodeId,
        selector
      });
      
      return result.nodeIds || [];
    } catch {
      return [];
    }
  }

  /**
   * Get bounding box for a node
   */
  async getNodeBounds(nodeId: number): Promise<{ x: number; y: number; width: number; height: number } | null> {
    try {
      const result = await this.sendCommand<{ model: { content: number[] } }>('DOM.getBoxModel', {
        nodeId
      });
      
      if (result.model && result.model.content) {
        const [x1, y1, x2, , , y3] = result.model.content;
        return {
          x: x1,
          y: y1,
          width: x2 - x1,
          height: y3 - y1
        };
      }
      
      return null;
    } catch {
      return null;
    }
  }

  /**
   * Click element in WebView by CSS selector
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
        clickCount: 1
      });
      
      await this.sendCommand('Input.dispatchMouseEvent', {
        type: 'mouseReleased',
        x: centerX,
        y: centerY,
        button: 'left',
        clickCount: 1
      });
      
      return true;
    } catch {
      return false;
    }
  }

  /**
   * Type text into focused element in WebView
   */
  async typeText(text: string): Promise<boolean> {
    try {
      for (const char of text) {
        await this.sendCommand('Input.dispatchKeyEvent', {
          type: 'char',
          text: char
        });
      }
      return true;
    } catch {
      return false;
    }
  }

  /**
   * Evaluate JavaScript in WebView
   */
  async evaluate<T = unknown>(expression: string): Promise<T | null> {
    try {
      const result = await this.sendCommand<{ result: { value: T } }>('Runtime.evaluate', {
        expression,
        returnByValue: true
      });
      return result.result?.value ?? null;
    } catch (e) {
      console.error('[CDP] evaluate error:', e);
      return null;
    }
  }

  /**
   * Take screenshot of WebView content
   */
  async captureScreenshot(): Promise<string | null> {
    try {
      const result = await this.sendCommand<{ data: string }>('Page.captureScreenshot', {
        format: 'png'
      });
      return result.data || null;
    } catch {
      return null;
    }
  }

  /**
   * Get all text content from WebView
   */
  async getAllText(): Promise<string> {
    return await this.evaluate<string>('document.body.innerText') || '';
  }

  /**
   * Find elements containing specific text
   */
  async findByText(text: string): Promise<Array<{ selector: string; bounds: { x: number; y: number; width: number; height: number } }>> {
    const results: Array<{ selector: string; bounds: { x: number; y: number; width: number; height: number } }> = [];
    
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
      
      const elements = await this.evaluate<Array<{
        tagName: string;
        id: string;
        className: string;
        x: number;
        y: number;
        width: number;
        height: number;
      }>>(script);
      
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
              height: el.height
            }
          });
        }
      }
    } catch {
      // Ignore errors
    }
    
    return results;
  }

  /**
   * Get full HTML source of the WebView page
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
   * Navigate to a URL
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
   * Get captured console log entries
   */
  getConsoleLogs(limit: number = 100): Array<{ level: string; text: string; timestamp: number }> {
    return this.consoleLogBuffer.slice(-limit);
  }

  /**
   * Clear console log buffer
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
        returnByValue: false
      });

      if (cdpResult.exceptionDetails) {
        const desc =
          cdpResult.exceptionDetails.exception?.description ||
          cdpResult.exceptionDetails.text ||
          '';
        if (/Content.Security.Policy|unsafe-eval|EvalError/i.test(desc)) {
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
   * Check if connected to WebView
   */
  isConnected(): boolean {
    return this.connected;
  }

  getConnectedPackageName(): string | null {
    return this.connectedPackageName;
  }
}

// Singleton instance
let chromeDevToolsBridgeInstance: ChromeDevToolsBridge | null = null;

export function getChromeDevToolsBridge(): ChromeDevToolsBridge {
  if (!chromeDevToolsBridgeInstance) {
    chromeDevToolsBridgeInstance = new ChromeDevToolsBridge();
  }
  return chromeDevToolsBridgeInstance;
}

export function createChromeDevToolsBridge(adb?: AdbClient): ChromeDevToolsBridge {
  return new ChromeDevToolsBridge(adb);
}
