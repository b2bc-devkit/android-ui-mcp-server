/**
 * MCP Tool: pw_scroll
 * JavaScript-based scrolling inside WebView content.
 */

import { isPlaywrightBootstrapError, PlaywrightController } from '../../playwright/controller.js';
import type { McpTool } from '../McpTool.js';

const controller = PlaywrightController.getInstance();

export interface PwScrollArgs {
  /** CSS/Playwright selector of the scrollable element (optional — defaults to page). */
  selector?: string;
  /** Horizontal scroll delta in pixels (positive = right, default: 0). */
  deltaX?: number;
  /** Vertical scroll delta in pixels (positive = down, default: 0). */
  deltaY?: number;
  /** CDP RPC timeout in milliseconds (default: 30000). */
  timeoutMs?: number;
  /** Optional package name to explicitly target a specific WebView. */
  packageName?: string;
}

/**
 * Builds a failure result for scroll operations, including bootstrap error
 * metadata when the WebView is unavailable.
 * @param error - The caught error.
 * @param packageName - Optional package name to include in the result.
 * @returns A tool result object with `success: false` and diagnostic metadata.
 */
function buildScrollFailureResult(error: unknown, packageName?: string): object {
  const result: Record<string, unknown> = {
    success: false,
    error: error instanceof Error ? error.message : String(error),
  };

  if (isPlaywrightBootstrapError(error)) {
    result.code = error.code;
    result.hint = 'Ensure a WebView with content is visible and connected first.';
    if (error.availablePackages.length > 0) {
      result.availablePackages = error.availablePackages;
    }
  }

  if (packageName) result.packageName = packageName;
  return result;
}

/**
 * Implements the `pw_scroll` MCP tool.
 * Scrolls an element (or the page) by a relative delta in a WebView using `element.scrollBy()` via the injected automation engine.
 */
export class ScrollTool implements McpTool {
  readonly name = 'pw_scroll';
  readonly description =
    `Scroll an element (or the page) by a relative delta using element.scrollBy().

Unlike ui_swipe which uses ADB native touch gestures, this tool uses JavaScript scrollBy()
and works even when CSS touch-action or pointer-events block native swipe gestures from
reaching the WebView content.

If no selector is provided, scrolls the document scrolling element (page-level scroll).

Examples:
- Scroll down 300px: pw_scroll with deltaY: 300
- Scroll up 200px: pw_scroll with deltaY: -200
- Scroll element: pw_scroll with selector: ".scroll-container", deltaY: 500`;
  readonly inputSchema = {
    type: 'object' as const,
    properties: {
      selector: {
        type: 'string',
        description:
          'CSS/Playwright selector of the scrollable element (optional — defaults to page)',
      },
      deltaX: {
        type: 'number',
        description: 'Horizontal scroll delta in pixels (positive = right, default: 0)',
      },
      deltaY: {
        type: 'number',
        description: 'Vertical scroll delta in pixels (positive = down, default: 0)',
      },
      timeoutMs: {
        type: 'number',
        description: 'CDP RPC timeout in milliseconds (default: 30000)',
      },
      packageName: {
        type: 'string',
        description: 'Optional package name for explicit WebView selection',
      },
    },
    required: [] as string[],
  };

  /**
   * MCP entry point — delegates to the internal execution method.
   * @param args - Raw arguments from the MCP client (validated against inputSchema).
   * @returns Tool result object with `success` boolean and data/error.
   */
  async execute(args: Record<string, unknown>): Promise<object> {
    return this.executePwScroll(args as unknown as PwScrollArgs);
  }

  /**
   * Sends a `scroll` request to the injected Playwright automation engine.
   * @param args - Validated arguments (selector, deltaX, deltaY, timeout, packageName).
   * @returns The engine response on success, or a structured failure result on error.
   */
  async executePwScroll(args: PwScrollArgs): Promise<object> {
    try {
      const response = await controller.request(
        'scroll',
        {
          selector: args.selector,
          deltaX: args.deltaX,
          deltaY: args.deltaY,
          packageName: args.packageName,
        },
        args.timeoutMs,
      );
      return response;
    } catch (error: unknown) {
      return buildScrollFailureResult(error, args.packageName);
    }
  }
}
