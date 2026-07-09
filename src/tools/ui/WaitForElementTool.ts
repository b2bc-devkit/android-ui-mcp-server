/**
 * MCP Tool: ui_waitForElement
 * Wait for an element to appear on screen (native UI or WebView DOM).
 */

import { resolveSelector } from '../../ui/selectorEngine.js';
import { getUiAutomatorBridge } from '../../ui/uiAutomatorBridge.js';
import { getChromeDevToolsBridge } from '../../webview/chromeDevTools.js';
import type { McpTool } from '../McpTool.js';

export interface WaitForElementArgs {
  /** Selector (native UI): XPath (//...), @id:, @desc:, @class:, @text:, or plain text. CSS selector when webview: true. */
  selector: string;
  /** Maximum time to wait in milliseconds (default: 10000). */
  timeoutMs?: number;
  /** Alias for timeoutMs. Maximum time to wait in milliseconds (default: 10000). */
  timeout?: number;
  /** If true, wait for a CSS selector in the connected WebView DOM. */
  webview?: boolean;
  /** How often to check for the element in milliseconds (default: 300). */
  pollIntervalMs?: number;
}

/**
 * Implements the `ui_waitForElement` MCP tool.
 * Waits for a UI element to appear on screen — either in native UI (via UIAutomator) or WebView DOM (via CDP).
 */
export class WaitForElementTool implements McpTool {
  readonly name = 'ui_waitForElement';
  readonly description =
    `Wait for a UI element to appear on the screen. Useful for waiting after navigation or loading.

Returns the element info once it appears, or an error if timeout is reached.

Use webview: true with a CSS selector to wait for a DOM element in the connected WebView.`;
  readonly inputSchema = {
    type: 'object' as const,
    properties: {
      selector: {
        type: 'string',
        description:
          'Selector (native UI): XPath (//...), @id:, @desc:, @class:, @text:, or plain text. CSS selector when webview: true.',
      },
      timeoutMs: {
        type: 'number',
        description: 'Maximum time to wait in milliseconds (default: 10000)',
        default: 10000,
      },
      timeout: {
        type: 'number',
        description: 'Alias for timeoutMs. Maximum time to wait in milliseconds (default: 10000).',
        default: 10000,
      },
      webview: {
        type: 'boolean',
        description: 'If true, wait for a CSS selector in the connected WebView DOM',
      },
      pollIntervalMs: {
        type: 'number',
        description:
          'How often to check for the element in milliseconds (default: 300). Lower values are more responsive but increase device/bridge load.',
        default: 300,
      },
    },
    required: ['selector'],
  };

  /**
   * MCP entry point — delegates to {@link executeWaitForElement}.
   * @param args - Raw arguments from the MCP client (validated against inputSchema).
   * @returns Tool result object with `success` boolean and data/error.
   */
  async execute(args: Record<string, unknown>): Promise<object> {
    return this.executeWaitForElement(args as unknown as WaitForElementArgs);
  }

  /**
   * Waits for an element to appear on screen — polling CDP in webview mode or UIAutomator in native mode.
   * @param args - Typed wait-for-element arguments.
   * @returns Element info once found or timeout error.
   */
  // biome-ignore lint/complexity/noExcessiveCognitiveComplexity: element wait with webview/native polling modes and timeout handling
  async executeWaitForElement(args: WaitForElementArgs): Promise<object> {
    // WebView DOM mode: poll CDP querySelectorAll
    if (args.webview) {
      const bridge = getChromeDevToolsBridge();
      if (!bridge.isConnected()) {
        return {
          success: false,
          error: 'Not connected to any WebView',
          errorCode: 'NOT_CONNECTED',
          hint: 'Connect first via ui_webview connect or any pw_* tool, then retry with webview: true',
        };
      }

      const timeoutMs = args.timeoutMs ?? args.timeout ?? 10000;
      const start = Date.now();
      const pollInterval = args.pollIntervalMs ?? 300;

      while (Date.now() - start < timeoutMs) {
        try {
          // biome-ignore lint/performance/noAwaitInLoops: sequential polling required
          const nodeIds = await bridge.querySelectorAll(args.selector);
          if (nodeIds.length > 0) {
            const bounds = await bridge.getNodeBounds(nodeIds[0]).catch(() => null);
            return {
              success: true,
              message: 'Element found',
              mode: 'webview',
              nodeId: nodeIds[0],
              bounds: bounds
                ? {
                    left: bounds.x,
                    top: bounds.y,
                    right: bounds.x + bounds.width,
                    bottom: bounds.y + bounds.height,
                  }
                : null,
              center: bounds
                ? {
                    x: Math.round(bounds.x + bounds.width / 2),
                    y: Math.round(bounds.y + bounds.height / 2),
                  }
                : null,
              elapsedMs: Date.now() - start,
            };
          }
        } catch {
          // Ignore transient errors, keep polling
        }
        await new Promise((resolve) => setTimeout(resolve, pollInterval));
      }

      return {
        success: false,
        error: `WebView element not found within ${timeoutMs}ms: ${args.selector}`,
        errorCode: 'TIMEOUT',
        mode: 'webview',
        timeoutMs,
      };
    }

    // Native UI mode
    const bridge = getUiAutomatorBridge();

    try {
      if (!args.selector) {
        return {
          success: false,
          error: 'Selector is required',
        };
      }

      const resolved = resolveSelector(args.selector);
      const element = await bridge.waitForElement(resolved.xpath, args.timeoutMs ?? args.timeout);

      if (!element) {
        return {
          success: false,
          error: `Element not found within timeout: ${args.selector}`,
          selectorType: resolved.type,
          resolvedXPath: resolved.xpath,
          timeoutMs: args.timeoutMs ?? args.timeout ?? 10000,
        };
      }

      return {
        success: true,
        message: 'Element found',
        element: {
          text: element.node.text,
          resourceId: element.node.resourceId,
          className: element.node.className,
          contentDesc: element.node.contentDesc,
          bounds: element.node.bounds,
          center: element.node.center,
        },
      };
    } catch (error: unknown) {
      const err = error as { message?: string };
      return {
        success: false,
        error: err.message || 'Wait for element failed',
      };
    }
  }
}
