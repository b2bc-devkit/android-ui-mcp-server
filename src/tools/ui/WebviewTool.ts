/**
 * MCP Tool: ui_webview
 * Interact with WebView content using Chrome DevTools Protocol
 */

import { AsyncLocalStorage } from 'node:async_hooks';
import { getChromeDevToolsBridge, type WebViewInfo } from '../../webview/chromeDevTools.js';
import type { McpTool } from '../McpTool.js';

// Serialized execution queue — ensures only one ui_webview operation runs at a time.
let webviewExecutionQueue: Promise<void> = Promise.resolve();
// AsyncLocalStorage flag used to detect reentrant (nested) ui_webview calls and prevent deadlocks.
const webviewExecutionContext = new AsyncLocalStorage<boolean>();

// Maximum time to wait for a queue slot before timing out (default: 20s, configurable via env).
const WEBVIEW_QUEUE_TIMEOUT_MS = Number.isFinite(Number(process.env.MCP_WEBVIEW_QUEUE_TIMEOUT_MS))
  ? Math.max(1000, Number(process.env.MCP_WEBVIEW_QUEUE_TIMEOUT_MS))
  : 20000;

/**
 * Waits for the previous queue slot to resolve, with a timeout to avoid indefinite blocking.
 * @param previous - The promise representing the previous queue slot.
 * @throws If the wait exceeds {@link WEBVIEW_QUEUE_TIMEOUT_MS}.
 */
async function waitForQueueSlot(previous: Promise<void>): Promise<void> {
  let timeoutHandle: ReturnType<typeof setTimeout> | null = null;

  try {
    await Promise.race([
      previous,
      new Promise<never>((_, reject) => {
        timeoutHandle = setTimeout(() => {
          reject(
            new Error(
              `ui_webview queue wait timeout after ${WEBVIEW_QUEUE_TIMEOUT_MS}ms. ` +
                'Possible lock contention or reentrant call.',
            ),
          );
        }, WEBVIEW_QUEUE_TIMEOUT_MS);
      }),
    ]);
  } finally {
    if (timeoutHandle) {
      clearTimeout(timeoutHandle);
    }
  }
}

/**
 * Runs a WebView operation exclusively, serializing concurrent calls via a promise queue.
 * Detects and blocks reentrant calls to prevent deadlocks.
 * @param operation - The async operation to run while holding the lock.
 * @returns The result of the operation.
 * @throws If a reentrant call is detected or the queue wait times out.
 */
async function runWebviewExclusively<T>(operation: () => Promise<T>): Promise<T> {
  if (webviewExecutionContext.getStore() === true) {
    throw new Error(
      'Reentrant ui_webview call detected (nested executeWebview while lock is held). ' +
        'This would deadlock and has been blocked by guard.',
    );
  }

  const previous = webviewExecutionQueue;
  let releaseQueue: () => void = () => undefined;
  const current = new Promise<void>((resolve) => {
    releaseQueue = resolve;
  });

  webviewExecutionQueue = previous.then(
    () => current,
    () => current,
  );

  const startedAt = Date.now();
  try {
    await waitForQueueSlot(previous);
    const waitedMs = Date.now() - startedAt;
    if (waitedMs > 1000) {
      console.error(`[WARN][WEBVIEW-LOCK] ui_webview waited ${waitedMs}ms for queue slot.`);
    }

    return await webviewExecutionContext.run(true, operation);
  } catch (error: unknown) {
    const err = error as { message?: string };
    console.error(`[ERROR][WEBVIEW-LOCK] ${err.message || 'ui_webview lock error'}`);
    throw error;
  } finally {
    releaseQueue();
  }
}

export interface WebviewArgs {
  /** Command to execute: list, connect, disconnect, querySelector, click, type, evaluate, getText, findByText, screenshot, getSource, navigate, getConsoleLog, clearConsoleLog. */
  command:
    | 'list'
    | 'connect'
    | 'disconnect'
    | 'querySelector'
    | 'click'
    | 'type'
    | 'evaluate'
    | 'getText'
    | 'findByText'
    | 'screenshot'
    | 'getSource'
    | 'navigate'
    | 'getConsoleLog'
    | 'clearConsoleLog';
  /** Package name for the connect command. If omitted, the first available WebView is connected automatically. */
  packageName?: string;
  /** CSS selector for querySelector/click commands. */
  selector?: string;
  /** Text for type/findByText commands. */
  text?: string;
  /** JavaScript code for the evaluate command. */
  script?: string;
  /** URL for the navigate command. */
  url?: string;
  /** Number of recent log lines to return for getConsoleLog (default: 100). */
  lines?: number;
}

/**
 * Implements the `ui_webview` MCP tool.
 * Interacts with WebView content using the Chrome DevTools Protocol — supports listing, connecting,
 * querying, clicking, typing, evaluating JS, taking screenshots, navigating, and console log management.
 */
export class WebviewTool implements McpTool {
  readonly name = 'ui_webview';
  readonly description = `Interact with WebView content using Chrome DevTools Protocol.

Commands:
- list: List all available WebViews for debugging
- connect: Connect to a specific WebView
- disconnect: Disconnect from current WebView
- querySelector: Find elements by CSS selector
- click: Click on element by CSS selector
- type: Type text into focused element
- evaluate: Execute JavaScript in WebView context
- getText: Get all text content from WebView
- findByText: Find elements containing specific text
- screenshot: Take screenshot of WebView content
- getSource: Get full HTML source of the page
- navigate: Navigate to a URL
- getConsoleLog: Get captured console log entries
- clearConsoleLog: Clear the console log buffer

This tool enables automation of web content inside Android WebViews,
which is not accessible through standard UIAutomator.

Useful for:
- Hybrid apps with WebView content
- In-app browsers
- Web-based UI components
- Apps using React Native, Cordova, etc.`;
  readonly inputSchema = {
    type: 'object' as const,
    properties: {
      command: {
        type: 'string',
        enum: [
          'list',
          'connect',
          'disconnect',
          'querySelector',
          'click',
          'type',
          'evaluate',
          'getText',
          'findByText',
          'screenshot',
          'getSource',
          'navigate',
          'getConsoleLog',
          'clearConsoleLog',
        ],
        description: 'Command to execute',
      },
      packageName: {
        type: 'string',
        description:
          'Package name for connect command. Optional — if omitted, the first available WebView is connected automatically.',
      },
      selector: {
        type: 'string',
        description: 'CSS selector for querySelector/click commands',
      },
      text: {
        type: 'string',
        description: 'Text for type/findByText commands',
      },
      script: {
        type: 'string',
        description: 'JavaScript code for evaluate command',
      },
      url: {
        type: 'string',
        description: 'URL for navigate command',
      },
      lines: {
        type: 'number',
        description:
          'Number of recent log lines to return for getConsoleLog command (default: 100)',
      },
    },
    required: ['command'],
  };

  /**
   * MCP entry point — delegates to {@link executeWebview} within an exclusive lock.
   * @param args - Raw arguments from the MCP client (validated against inputSchema).
   * @returns Tool result object with `success` boolean and data/error.
   */
  async execute(args: Record<string, unknown>): Promise<object> {
    return this.executeWebview(args as unknown as WebviewArgs);
  }

  /**
   * Dispatches the WebView command to the Chrome DevTools Protocol bridge.
   * All operations run inside an exclusive serialization lock to prevent concurrent CDP access.
   * @param args - Typed webview arguments.
   * @returns Command result or error.
   */
  async executeWebview(args: WebviewArgs): Promise<object> {
    return runWebviewExclusively(
      // biome-ignore lint/complexity/noExcessiveCognitiveComplexity: webview dispatcher with list/connect/disconnect/eval/scroll/click and many sub-commands
      async () => {
        const bridge = getChromeDevToolsBridge();

        try {
          switch (args.command) {
            case 'list': {
              const webviews = await bridge.listWebViews();

              return {
                success: true,
                webviews: webviews.map((wv: WebViewInfo) => ({
                  packageName: wv.packageName,
                  socketName: wv.socketName,
                  pid: wv.pid,
                })),
                count: webviews.length,
                hint:
                  webviews.length === 0
                    ? 'No WebViews found. Make sure the app has a visible WebView and webContentsDebuggingEnabled is true.'
                    : 'Use the "connect" command to start interacting with a WebView. If multiple WebViews are available, provide packageName to pick a specific one. If omitted, the first available WebView is used automatically.',
              };
            }

            case 'connect': {
              const webviews = await bridge.listWebViews();

              let target: WebViewInfo | undefined;

              if (args.packageName) {
                // Explicit package name provided — match by resolved package name or socket name
                const packageName = args.packageName;
                target = webviews.find(
                  (wv: WebViewInfo) =>
                    wv.packageName.includes(packageName) || wv.socketName.includes(packageName),
                );
                if (!target) {
                  return {
                    success: false,
                    error: `No WebView found for package: ${packageName}`,
                    availableWebViews: webviews.map((wv: WebViewInfo) => ({
                      packageName: wv.packageName,
                      socketName: wv.socketName,
                      pid: wv.pid,
                    })),
                    hint: 'Use command: "list" to see all available WebViews with their resolved package names and socket names.',
                  };
                }
              } else {
                // Auto-connect: pick the first available WebView
                if (webviews.length === 0) {
                  return {
                    success: false,
                    error:
                      'No WebViews available. Make sure an app with a visible WebView is in the foreground and webContentsDebuggingEnabled is true.',
                    hint: 'Provide packageName to connect to a specific app.',
                  };
                }
                target = webviews[0];
              }

              const connected = await bridge.connect(target);

              if (!connected) {
                const reason = bridge.getLastConnectError();
                return {
                  success: false,
                  error: reason
                    ? `Failed to connect to WebView. Reason: ${reason}`
                    : 'Failed to connect to WebView. Reason unavailable.',
                  details: {
                    packageName: target.packageName,
                    socketName: target.socketName,
                    hint: 'Ensure WebView screen is visible and app enables WebView debugging (WebView.setWebContentsDebuggingEnabled(true)).',
                  },
                };
              }

              const cspInfo = await bridge.detectCspBlocking().catch(() => null);
              const cspBlocking = cspInfo?.blocked ?? false;

              return {
                success: true,
                message: `Connected to WebView: ${target.packageName}`,
                socketName: target.socketName,
                cspBlocking,
                ...(cspBlocking
                  ? {
                      cspHint:
                        'This WebView has a Content-Security-Policy that blocks eval(). ' +
                        'pw_* eval-based tools will timeout. Use pw_getPageInfo, pw_querySelector, ' +
                        'pw_getText, or pw_click; or add unsafe-eval to CSP script-src in debug builds.',
                    }
                  : {}),
              };
            }

            case 'disconnect': {
              await bridge.disconnect();

              return {
                success: true,
                message: 'Disconnected from WebView',
              };
            }

            case 'querySelector': {
              if (!bridge.isConnected()) {
                return {
                  success: false,
                  error: 'Not connected to any WebView. Use "connect" command first.',
                };
              }

              if (!args.selector) {
                return {
                  success: false,
                  error: 'selector is required for querySelector command',
                };
              }

              const nodeIds = await bridge.querySelectorAll(args.selector);

              if (nodeIds.length === 0) {
                return {
                  success: false,
                  error: `No elements found for selector: ${args.selector}`,
                };
              }

              // Get bounds for first element
              const bounds = await bridge.getNodeBounds(nodeIds[0]);

              return {
                success: true,
                elementsFound: nodeIds.length,
                firstElement: {
                  nodeId: nodeIds[0],
                  bounds,
                },
              };
            }

            case 'click': {
              if (!bridge.isConnected()) {
                return {
                  success: false,
                  error: 'Not connected to any WebView. Use "connect" command first.',
                };
              }

              if (!args.selector) {
                return {
                  success: false,
                  error: 'selector is required for click command',
                };
              }

              const clicked = await bridge.clickElement(args.selector);

              return {
                success: clicked,
                message: clicked
                  ? `Clicked element: ${args.selector}`
                  : `Failed to click element: ${args.selector}`,
              };
            }

            case 'type': {
              if (!bridge.isConnected()) {
                return {
                  success: false,
                  error: 'Not connected to any WebView. Use "connect" command first.',
                };
              }

              if (!args.text) {
                return {
                  success: false,
                  error: 'text is required for type command',
                };
              }

              const typed = await bridge.typeText(args.text);

              return {
                success: typed,
                message: typed ? 'Text typed successfully' : 'Failed to type text',
              };
            }

            case 'evaluate': {
              if (!bridge.isConnected()) {
                return {
                  success: false,
                  error: 'Not connected to any WebView. Use "connect" command first.',
                };
              }

              if (!args.script) {
                return {
                  success: false,
                  error: 'script is required for evaluate command',
                };
              }

              const result = await bridge.evaluate(args.script);

              return {
                success: true,
                result,
              };
            }

            case 'getText': {
              if (!bridge.isConnected()) {
                return {
                  success: false,
                  error: 'Not connected to any WebView. Use "connect" command first.',
                };
              }

              const text = await bridge.getAllText();

              return {
                success: true,
                text,
              };
            }

            case 'findByText': {
              if (!bridge.isConnected()) {
                return {
                  success: false,
                  error: 'Not connected to any WebView. Use "connect" command first.',
                };
              }

              if (!args.text) {
                return {
                  success: false,
                  error: 'text is required for findByText command',
                };
              }

              const elements = await bridge.findByText(args.text);

              if (elements.length === 0) {
                return {
                  success: false,
                  error: `No elements found containing text: ${args.text}`,
                };
              }

              return {
                success: true,
                elements,
                count: elements.length,
              };
            }

            case 'screenshot': {
              if (!bridge.isConnected()) {
                return {
                  success: false,
                  error: 'Not connected to any WebView. Use "connect" command first.',
                };
              }

              const base64 = await bridge.captureScreenshot();

              if (!base64) {
                return {
                  success: false,
                  error: 'Failed to capture WebView screenshot',
                };
              }

              return {
                success: true,
                base64,
                mimeType: 'image/png',
              };
            }

            case 'getSource': {
              if (!bridge.isConnected()) {
                return {
                  success: false,
                  error: 'Not connected to any WebView. Use "connect" command first.',
                  errorCode: 'WEBVIEW_NOT_CONNECTED',
                };
              }
              const source = await bridge.getPageSource();
              if (!source) {
                return { success: false, error: 'Failed to get page source' };
              }
              return { success: true, source, length: source.length };
            }

            case 'navigate': {
              if (!bridge.isConnected()) {
                return {
                  success: false,
                  error: 'Not connected to any WebView. Use "connect" command first.',
                  errorCode: 'WEBVIEW_NOT_CONNECTED',
                };
              }
              if (!args.url) {
                return { success: false, error: 'url is required for navigate command' };
              }
              const navigated = await bridge.navigate(args.url);
              return { success: navigated, url: args.url };
            }

            case 'getConsoleLog': {
              if (!bridge.isConnected()) {
                return {
                  success: false,
                  error: 'Not connected to any WebView. Use "connect" command first.',
                  errorCode: 'WEBVIEW_NOT_CONNECTED',
                };
              }
              const limit = args.lines ?? 100;
              const logs = bridge.getConsoleLogs(limit);
              return { success: true, count: logs.length, logs };
            }

            case 'clearConsoleLog': {
              if (!bridge.isConnected()) {
                return {
                  success: false,
                  error: 'Not connected to any WebView. Use "connect" command first.',
                  errorCode: 'WEBVIEW_NOT_CONNECTED',
                };
              }
              bridge.clearConsoleLogs();
              return { success: true };
            }

            default: {
              const validCommands = [
                'list',
                'connect',
                'disconnect',
                'querySelector',
                'click',
                'type',
                'evaluate',
                'getText',
                'findByText',
                'screenshot',
                'getSource',
                'navigate',
                'getConsoleLog',
                'clearConsoleLog',
              ];
              return {
                success: false,
                error: `Unknown command: "${args.command}". Must be one of: ${validCommands.join(', ')}.`,
              };
            }
          }
        } catch (error: unknown) {
          const err = error as { message?: string };
          return {
            success: false,
            error: err.message || 'WebView operation failed',
          };
        }
      },
    );
  }
}
