/**
 * MCP Tool: pw_scrollIntoView
 * JavaScript-based scrolling inside WebView content.
 */

import { isPlaywrightBootstrapError, PlaywrightController } from '../../playwright/controller.js';
import type { McpTool } from '../McpTool.js';

const controller = PlaywrightController.getInstance();

export interface PwScrollIntoViewArgs {
  /** CSS/Playwright selector of the element to scroll into view. */
  selector: string;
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
 * Implements the `pw_scrollIntoView` MCP tool.
 * Scrolls an element into the visible viewport in a WebView using `element.scrollIntoView()` via the injected automation engine.
 */
export class ScrollIntoViewTool implements McpTool {
  readonly name = 'pw_scrollIntoView';
  readonly description =
    `Scroll an element into the visible viewport using element.scrollIntoView().

The element is scrolled to the center of the viewport with smooth behavior.
Useful for bringing off-screen elements into view before interacting with them.`;
  readonly inputSchema = {
    type: 'object' as const,
    properties: {
      selector: {
        type: 'string',
        description: 'CSS/Playwright selector of the element to scroll into view',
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
    required: ['selector'],
  };

  /**
   * MCP entry point — delegates to the internal execution method.
   * @param args - Raw arguments from the MCP client (validated against inputSchema).
   * @returns Tool result object with `success` boolean and data/error.
   */
  async execute(args: Record<string, unknown>): Promise<object> {
    return this.executePwScrollIntoView(args as unknown as PwScrollIntoViewArgs);
  }

  /**
   * Sends a `scrollIntoView` request to the injected Playwright automation engine.
   * @param args - Validated arguments (selector, timeout, packageName).
   * @returns The engine response on success, or a structured failure result on error.
   */
  async executePwScrollIntoView(args: PwScrollIntoViewArgs): Promise<object> {
    try {
      const response = await controller.request(
        'scrollIntoView',
        {
          selector: args.selector,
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
