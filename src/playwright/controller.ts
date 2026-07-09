import { WebviewTool } from '../tools/ui/WebviewTool.js';
import { getChromeDevToolsBridge } from '../webview/chromeDevTools.js';
import { PLAYWRIGHT_WEBVIEW_PAYLOAD, PLAYWRIGHT_WEBVIEW_PAYLOAD_VERSION } from './payload.js';

// Shared WebviewTool instance used by the Playwright controller to drive the
// Chrome DevTools/WebView bridge (list/connect/evaluate commands).
const webviewTool = new WebviewTool();
const executeWebview = (args: Record<string, unknown>) => webviewTool.execute(args);
const TRANSIENT_ERROR_RE = /timeout|WebSocket|closed|not connected|RPC not initialized/i;

/**
 * Error codes that {@link PlaywrightBootstrapError} can carry, indicating
 * which stage of WebView bootstrap failed.
 */
export type PlaywrightBootstrapErrorCode =
  | 'WEBVIEW_ENUMERATION_FAILED'
  | 'NO_WEBVIEW_AVAILABLE'
  | 'MULTIPLE_WEBVIEWS_REQUIRE_SELECTION'
  | 'PREFERRED_PACKAGE_WEBVIEW_NOT_FOUND'
  | 'WEBVIEW_CONNECT_FAILED';

/**
 * Error thrown when Playwright/WebView bootstrap (connection or payload
 * injection) fails. Carries a structured code and the list of available
 * packages so callers can present actionable diagnostics.
 */
export class PlaywrightBootstrapError extends Error {
  readonly code: PlaywrightBootstrapErrorCode;
  readonly preferredPackageName?: string;
  readonly availablePackages: string[];

  /**
   * @param code - One of {@link PlaywrightBootstrapErrorCode}.
   * @param message - Human-readable error message.
   * @param options - Optional preferred package name and available packages list.
   */
  constructor(
    code: PlaywrightBootstrapErrorCode,
    message: string,
    options?: {
      preferredPackageName?: string;
      availablePackages?: string[];
    },
  ) {
    super(message);
    this.name = 'PlaywrightBootstrapError';
    this.code = code;
    this.preferredPackageName = options?.preferredPackageName;
    this.availablePackages = options?.availablePackages || [];
  }
}

/**
 * Type guard for {@link PlaywrightBootstrapError}.
 * @param error - Any unknown value.
 * @returns `true` if the value is a PlaywrightBootstrapError.
 */
export function isPlaywrightBootstrapError(error: unknown): error is PlaywrightBootstrapError {
  return error instanceof PlaywrightBootstrapError;
}

/** JSON-RPC 2.0 response envelope returned by the in-WebView RPC bridge. */
export interface PlaywrightRpcResponse {
  jsonrpc: '2.0';
  id: number;
  result?: unknown;
  error?: { message: string };
}

/**
 * Singleton controller that drives a WebView via the injected Playwright-like
 * RPC payload. Serializes all requests through a queue, auto-connects to the
 * appropriate WebView, injects the payload, and sends JSON-RPC requests
 * that are handled inside the WebView by `window.__MCP_PW_RPC`.
 */
export class PlaywrightController {
  private static instance: PlaywrightController | null = null;
  private lastId = 0;
  private requestQueue: Promise<void> = Promise.resolve();
  private heartbeatTimer: ReturnType<typeof setInterval> | null = null;

  private static readonly REQUEST_QUEUE_TIMEOUT_MS = Number.isFinite(
    Number(process.env.MCP_PLAYWRIGHT_QUEUE_TIMEOUT_MS),
  )
    ? Math.max(1000, Number(process.env.MCP_PLAYWRIGHT_QUEUE_TIMEOUT_MS))
    : 20000;

  /**
   * Returns the singleton PlaywrightController instance, starting the heartbeat on first access.
   * @returns The shared PlaywrightController.
   */
  static getInstance(): PlaywrightController {
    if (!PlaywrightController.instance) {
      PlaywrightController.instance = new PlaywrightController();
      PlaywrightController.instance.startHeartbeat();
    }
    return PlaywrightController.instance;
  }

  private startHeartbeat(): void {
    if (this.heartbeatTimer) return;

    this.heartbeatTimer = setInterval(async () => {
      try {
        const bridge = getChromeDevToolsBridge();
        if (!bridge.isConnected()) return;
        await this.evaluate('1+1');
      } catch {
        // Keepalive is best-effort; ignore transient heartbeat errors.
      }
    }, 60_000);
  }

  /**
   * Stop the keepalive heartbeat timer.
   */
  stopHeartbeat(): void {
    if (this.heartbeatTimer) {
      clearInterval(this.heartbeatTimer);
      this.heartbeatTimer = null;
    }
  }

  private async ensureConnected(
    preferredPackageName?: string,
    forceReconnect = false,
  ): Promise<void> {
    const bridge = getChromeDevToolsBridge();

    if (!forceReconnect && bridge.isConnected()) {
      const connectedPackageName = bridge.getConnectedPackageName();
      if (
        !preferredPackageName ||
        !connectedPackageName ||
        connectedPackageName === preferredPackageName
      ) {
        return;
      }
      // Different package requested — disconnect and reconnect below
      await bridge.disconnect();
    } else if (forceReconnect && bridge.isConnected()) {
      // Stale connection — force teardown and rebuild
      await bridge.disconnect();
    }

    // Fast path: re-connect to same socket without full re-enumeration when possible
    if (!preferredPackageName && !forceReconnect === false) {
      const reconnected = await bridge.reconnect();
      if (reconnected) return;
    }

    const listResult = await executeWebview({ command: 'list' });
    if (!listResult || (listResult as { success?: boolean }).success === false) {
      const error = (listResult as { error?: string }).error || 'Unable to enumerate WebViews';
      throw new PlaywrightBootstrapError('WEBVIEW_ENUMERATION_FAILED', error, {
        preferredPackageName,
      });
    }

    const webviews = (listResult as { webviews?: Array<{ packageName?: string }> }).webviews || [];
    const availablePackages = webviews
      .map((wv) => wv.packageName)
      .filter((name): name is string => Boolean(name));

    if (webviews.length === 0) {
      throw new PlaywrightBootstrapError(
        'NO_WEBVIEW_AVAILABLE',
        'No debuggable WebView found. Open a screen with WebView content and ensure webContentsDebuggingEnabled=true.',
        { preferredPackageName, availablePackages },
      );
    }

    let packageName = preferredPackageName;
    if (!packageName) {
      if (webviews.length === 1) {
        packageName = webviews[0].packageName;
      } else {
        const available = availablePackages.join(', ');
        throw new PlaywrightBootstrapError(
          'MULTIPLE_WEBVIEWS_REQUIRE_SELECTION',
          `Not connected to any WebView. Multiple WebViews detected (${available || 'unknown'}). Connect explicitly via ui_webview connect or pass packageName.`,
          { preferredPackageName, availablePackages },
        );
      }
    }

    const preferredTargetExists = webviews.some(
      (wv) => wv.packageName === packageName || wv.packageName?.includes(packageName || ''),
    );
    if (!preferredTargetExists) {
      throw new PlaywrightBootstrapError(
        'PREFERRED_PACKAGE_WEBVIEW_NOT_FOUND',
        `No WebView found for package: ${packageName}`,
        { preferredPackageName: packageName, availablePackages },
      );
    }

    const connectResult = await executeWebview({ command: 'connect', packageName });
    if (!connectResult || (connectResult as { success?: boolean }).success === false) {
      const error =
        (connectResult as { error?: string }).error ||
        `Failed to connect to WebView for package: ${packageName}`;
      throw new PlaywrightBootstrapError(
        'WEBVIEW_CONNECT_FAILED',
        `Playwright WebView bootstrap failed for package '${packageName}': ${error}`,
        { preferredPackageName: packageName, availablePackages },
      );
    }
  }

  private async evaluate(script: string): Promise<unknown> {
    const result = await executeWebview({ command: 'evaluate', script });
    if (!result || (result as { success?: boolean }).success === false) {
      const error = (result as { error?: string }).error || 'WebView evaluation failed';
      throw new Error(error);
    }
    return (result as { result?: unknown }).result;
  }

  /**
   * Ensures the Playwright RPC payload is injected into the connected WebView.
   * Re-injects if the version is missing or stale, and installs React helper hooks.
   * @param preferredPackageName - Optional package name to connect to.
   * @throws PlaywrightBootstrapError if connection or injection fails.
   */
  async ensureInjected(preferredPackageName?: string): Promise<void> {
    await this.ensureConnected(preferredPackageName);
    const checkScript = `(() => Boolean(window.__MCP_PW_RPC && window.__MCP_PW_RPC.version === '${PLAYWRIGHT_WEBVIEW_PAYLOAD_VERSION}'))()`;
    const injected = await this.evaluate(checkScript);
    if (injected === true) {
      await this.evaluate(`(() => {
        if (!window.__mcp_getReactProps) {
          window.__mcp_getReactProps = function(el) {
            try {
              const k = Object.keys(el || {}).find((key) => key.startsWith('__reactProps$'));
              return k ? el[k] : null;
            } catch {
              return null;
            }
          };
        }
        if (!window.__mcp_getReactFiber) {
          window.__mcp_getReactFiber = function(el) {
            try {
              const k = Object.keys(el || {}).find((key) => key.startsWith('__reactFiber$'));
              return k ? el[k] : null;
            } catch {
              return null;
            }
          };
        }
        return true;
      })()`);
      return;
    }
    await this.evaluate(PLAYWRIGHT_WEBVIEW_PAYLOAD);
    await this.evaluate(`(() => {
      if (!window.__mcp_getReactProps) {
        window.__mcp_getReactProps = function(el) {
          try {
            const k = Object.keys(el || {}).find((key) => key.startsWith('__reactProps$'));
            return k ? el[k] : null;
          } catch {
            return null;
          }
        };
      }
      if (!window.__mcp_getReactFiber) {
        window.__mcp_getReactFiber = function(el) {
          try {
            const k = Object.keys(el || {}).find((key) => key.startsWith('__reactFiber$'));
            return k ? el[k] : null;
          } catch {
            return null;
          }
        };
      }
      return true;
    })()`);
    const verified = await this.evaluate(checkScript);
    if (verified !== true) {
      throw new Error('Playwright payload injection failed: RPC not initialized after injection');
    }
  }

  private async postRequest(
    id: number,
    method: string,
    params: Record<string, unknown>,
  ): Promise<void> {
    const payload = JSON.stringify({ jsonrpc: '2.0', id, method, params });
    const script = `(() => { if (!window.__MCP_PW_RPC) { throw new Error('RPC not initialized'); } window.__MCP_PW_RPC.handleRequest(${payload}); return true; })()`;
    await this.evaluate(script);
  }

  private async getResponse(id: number): Promise<PlaywrightRpcResponse | null> {
    const script = `(() => { if (!window.__MCP_PW_RPC) { return null; } return window.__MCP_PW_RPC.getResponse(${id}); })()`;
    const response = await this.evaluate(script);
    return response as PlaywrightRpcResponse | null;
  }

  private async waitForResponse(id: number, timeoutMs: number): Promise<PlaywrightRpcResponse> {
    const start = Date.now();
    while (Date.now() - start < timeoutMs) {
      // biome-ignore lint/performance/noAwaitInLoops: sequential polling required
      const response = await this.getResponse(id);
      if (response) {
        return response;
      }
      await new Promise((resolve) => setTimeout(resolve, 100));
    }
    throw new Error('Playwright RPC timeout');
  }

  private async waitForQueueSlot(previous: Promise<void>): Promise<void> {
    let timeoutHandle: ReturnType<typeof setTimeout> | null = null;

    try {
      await Promise.race([
        previous,
        new Promise<never>((_, reject) => {
          timeoutHandle = setTimeout(() => {
            reject(
              new Error(
                `Playwright request queue wait timeout after ${PlaywrightController.REQUEST_QUEUE_TIMEOUT_MS}ms.`,
              ),
            );
          }, PlaywrightController.REQUEST_QUEUE_TIMEOUT_MS);
        }),
      ]);
    } finally {
      if (timeoutHandle) {
        clearTimeout(timeoutHandle);
      }
    }
  }

  private async runSerialized<T>(operation: () => Promise<T>): Promise<T> {
    const previous = this.requestQueue;
    let releaseQueue: () => void = () => undefined;
    const current = new Promise<void>((resolve) => {
      releaseQueue = resolve;
    });

    this.requestQueue = previous.then(
      () => current,
      () => current,
    );

    const startedAt = Date.now();
    try {
      await this.waitForQueueSlot(previous);
      const waitedMs = Date.now() - startedAt;
      if (waitedMs > 1000) {
        console.error(`[WARN][PW-QUEUE] waited ${waitedMs}ms for Playwright request slot.`);
      }

      return await operation();
    } finally {
      releaseQueue();
    }
  }

  /**
   * Sends a JSON-RPC request to the WebView RPC bridge and awaits the response.
   * Requests are serialized through a queue. Auto-reconnects on transient errors.
   * @param method - The RPC method name (handled by `window.__MCP_PW_RPC`).
   * @param params - Parameters object for the method.
   * @param timeoutMs - Response timeout in milliseconds (default 30000).
   * @returns The JSON-RPC response from the WebView.
   * @throws Error if the request times out or the WebView is unreachable.
   */
  async request(
    method: string,
    params: Record<string, unknown>,
    timeoutMs = 30000,
  ): Promise<PlaywrightRpcResponse> {
    return this.runSerialized(async () => {
      const preferredPackageName =
        typeof params.packageName === 'string' ? params.packageName : undefined;
      const bridge = getChromeDevToolsBridge();
      let preReconnectPageInfo: {
        url: string | null;
        title: string | null;
        cspBlocking: boolean;
      } | null = null;
      try {
        await this.ensureInjected(preferredPackageName);
      } catch (firstErr: unknown) {
        // Auto-reconnect: if something went wrong during bootstrap, force a full
        // reconnect cycle once before giving up.
        const msg = String((firstErr as { message?: string }).message ?? '');
        const isTransient = TRANSIENT_ERROR_RE.test(msg);
        if (!isTransient) throw firstErr;

        try {
          if (bridge.isConnected()) {
            preReconnectPageInfo = await bridge.getPageInfo();
          }
        } catch {
          preReconnectPageInfo = null;
        }

        console.error(
          `[WARN][PW-QUEUE] WebView session lost (${msg}), attempting auto-reconnect...`,
        );
        await this.ensureConnected(preferredPackageName, true);
        await this.ensureInjected(preferredPackageName);
        const postReconnectPageInfo = await bridge.getPageInfo();
        if (
          preReconnectPageInfo &&
          (preReconnectPageInfo.url || preReconnectPageInfo.title) &&
          (postReconnectPageInfo.url || postReconnectPageInfo.title) &&
          (preReconnectPageInfo.url !== postReconnectPageInfo.url ||
            preReconnectPageInfo.title !== postReconnectPageInfo.title)
        ) {
          throw new Error(
            `WebView reconnected but page changed (before: ${preReconnectPageInfo.title || '<no-title>'} ${preReconnectPageInfo.url || '<no-url>'}, after: ${postReconnectPageInfo.title || '<no-title>'} ${postReconnectPageInfo.url || '<no-url>'}).`,
          );
        }
      }
      const id = ++this.lastId;
      await this.postRequest(id, method, params);
      return this.waitForResponse(id, timeoutMs);
    });
  }
}
