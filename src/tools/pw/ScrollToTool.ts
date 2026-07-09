/**
 * MCP Tool: pw_scrollTo
 * JavaScript-based scrolling inside WebView content.
 */

import { isPlaywrightBootstrapError, PlaywrightController } from '../../playwright/controller.js';
import type { McpTool } from '../McpTool.js';

const controller = PlaywrightController.getInstance();

export interface PwScrollToArgs {
  /** CSS/Playwright selector of the scrollable element (optional — defaults to page). */
  selector?: string;
  /** Absolute horizontal scroll position in pixels. */
  x?: number;
  /** Absolute vertical scroll position in pixels. */
  y?: number;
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
 * Implements the `pw_scrollTo` MCP tool.
 * Scrolls an element (or the page) to an absolute position in a WebView using `element.scrollTo()` via the injected automation engine.
 */
export class ScrollToTool implements McpTool {
  readonly name = 'pw_scrollTo';
  readonly description =
    `Scroll an element (or the page) to an absolute position using element.scrollTo().

Sets the scroll position to exact x/y coordinates. If no selector is provided,
scrolls the document scrolling element.

Example: pw_scrollTo with x: 0, y: 0 scrolls back to top.`;
  readonly inputSchema = {
    type: 'object' as const,
    properties: {
      selector: {
        type: 'string',
        description:
          'CSS/Playwright selector of the scrollable element (optional — defaults to page)',
      },
      x: { type: 'number', description: 'Absolute horizontal scroll position in pixels' },
      y: { type: 'number', description: 'Absolute vertical scroll position in pixels' },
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
    return this.executePwScrollTo(args as unknown as PwScrollToArgs);
  }

  /**
   * Sends a `scrollTo` request to the injected Playwright automation engine.
   * @param args - Validated arguments (selector, x, y, timeout, packageName).
   * @returns The engine response on success, or a structured failure result on error.
   */
  async executePwScrollTo(args: PwScrollToArgs): Promise<object> {
    try {
      const response = await controller.request(
        'scrollTo',
        {
          selector: args.selector,
          x: args.x,
          y: args.y,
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
