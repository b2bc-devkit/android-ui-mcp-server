/**
 * MCP Tool: ui_scrollTo
 * Scroll until an element becomes visible
 */

import { getAdbClient } from '../../adb/adbClient.js';
import { resolveSelector } from '../../ui/selectorEngine.js';
import { getUiAutomatorBridge } from '../../ui/uiAutomatorBridge.js';
import { getChromeDevToolsBridge } from '../../webview/chromeDevTools.js';
import type { McpTool } from '../McpTool.js';

export interface ScrollToArgs {
  /** Selector for the element to find. Supports XPath (//...), @id:, @desc:, @class:, @text:, plain text, or CSS (webview mode). Omit for free-scroll mode. */
  selector?: string;
  /** Direction to scroll (default: down). Ignored in webview mode. */
  direction?: 'up' | 'down' | 'left' | 'right';
  /** Maximum number of scroll attempts when searching for an element (default: 10). Ignored in webview mode. */
  maxScrolls?: number;
  /** Number of swipes to perform when no selector is given (free-scroll mode). Default: 1. */
  scrollAmount?: number;
  /** Percentage of screen to scroll each time (default: 50). Ignored in webview mode. */
  scrollPercent?: number;
  /** If true, scroll to a CSS selector inside the connected WebView using scrollIntoView(). */
  webview?: boolean;
  /** Optional device serial when multiple devices are connected. */
  serial?: string;
}

/**
 * Implements the `ui_scrollTo` MCP tool.
 * Scrolls until an element matching the selector becomes visible, or performs a free directional scroll.
 * Supports both native UI (via swipes) and WebView (via scrollIntoView) modes.
 */
export class ScrollToTool implements McpTool {
  readonly name = 'ui_scrollTo';
  readonly description =
    `Scroll until an element matching the selector becomes visible, or perform a free directional scroll.

When 'selector' is provided:
1. Checks if element is already visible
2. Performs swipes in the specified direction
3. Stops when element is found or max attempts reached

When 'selector' is omitted:
- Performs 'scrollAmount' free-scroll swipes in 'direction' (default: 1 swipe downward).

Selector formats (native mode):
  //xpath/expression       - XPath (any expression starting with // or (/))
  @id:resource.id/name     - resource-id match
  @desc:content desc       - content-desc match
  @class:android.widget.X  - class/className match
  @text:exact text         - explicit text match
  plain text               - shorthand for @text:

WebView mode (webview: true): CSS selector, uses scrollIntoView().

Useful for:
- Finding items in long lists
- Scrolling to specific settings
- Navigating feeds`;
  readonly inputSchema = {
    type: 'object' as const,
    properties: {
      selector: {
        type: 'string',
        description:
          'Selector for the element to find. Supports XPath (//...), @id:, @desc:, @class:, @text:, plain text, or CSS (webview mode). Omit to perform a free directional scroll without searching for an element.',
      },
      direction: {
        type: 'string',
        enum: ['up', 'down', 'left', 'right'],
        description: 'Direction to scroll (default: down). Ignored in webview mode.',
      },
      maxScrolls: {
        type: 'number',
        description:
          'Maximum number of scroll attempts when searching for element (default: 10). Ignored in webview mode.',
      },
      scrollAmount: {
        type: 'number',
        description:
          'Number of swipes to perform when no selector is given (free-scroll mode). Default: 1.',
      },
      scrollPercent: {
        type: 'number',
        description:
          'Percentage of screen to scroll each time (default: 50). Ignored in webview mode.',
      },
      webview: {
        type: 'boolean',
        description:
          'If true, scroll to a CSS selector inside the connected WebView using scrollIntoView().',
      },
      serial: {
        type: 'string',
        description: 'Optional device serial to target when multiple Android devices are connected',
      },
    },
    required: [],
  };

  /**
   * MCP entry point — delegates to {@link executeScrollTo}.
   * @param args - Raw arguments from the MCP client (validated against inputSchema).
   * @returns Tool result object with `success` boolean and data/error.
   */
  async execute(args: Record<string, unknown>): Promise<object> {
    return this.executeScrollTo(args as unknown as ScrollToArgs);
  }

  /**
   * Scrolls until an element becomes visible or performs a free directional scroll.
   * In webview mode, uses CDP scrollIntoView(); in native mode, performs swipe gestures.
   * @param args - Typed scroll-to arguments.
   * @returns Scroll result with element info or error.
   */
  // biome-ignore lint/complexity/noExcessiveCognitiveComplexity: scroll with webview/native modes, free-scroll, and element-search with swipe retry
  async executeScrollTo(args: ScrollToArgs): Promise<object> {
    // WebView mode: use scrollIntoView() via CDP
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

      const script = `(() => {
      const el = document.querySelector(${JSON.stringify(args.selector)});
      if (!el) return { ok: false, reason: 'element not found' };
      el.scrollIntoView({ behavior: 'smooth', block: 'center' });
      const r = el.getBoundingClientRect();
      return { ok: true, visible: r.top >= 0 && r.bottom <= window.innerHeight };
    })()`;

      try {
        const result = (await bridge.evaluate(script)) as {
          ok?: boolean;
          reason?: string;
          visible?: boolean;
        } | null;
        if (!result?.ok) {
          return {
            success: false,
            error: result?.reason ?? 'element not found',
            errorCode: 'ELEMENT_NOT_FOUND',
            selector: args.selector,
            mode: 'webview',
            hint: 'Use querySelector-compatible CSS selector. If the element is inside a scrollable container, call scrollIntoView manually via pw_eval.',
          };
        }
        return {
          success: true,
          message: 'Scrolled element into view',
          mode: 'webview',
          selector: args.selector,
          visible: result.visible,
          packageName: bridge.getConnectedPackageName(),
        };
      } catch (err: unknown) {
        const e = err as { message?: string };
        return {
          success: false,
          error: e.message ?? 'evaluate failed',
          mode: 'webview',
        };
      }
    }

    // Native mode
    const bridge = getUiAutomatorBridge();
    const adb = getAdbClient(args.serial);
    const direction = args.direction || 'down';
    const maxScrolls = args.maxScrolls || 10;
    const scrollPercent = args.scrollPercent || 50;

    try {
      // Get screen size (needed for both free-scroll and element-search)
      const screenSize = await adb.getScreenSize();
      if (!screenSize) {
        return { success: false, error: 'Could not get screen size' };
      }

      const { width, height } = screenSize;
      const centerX = width / 2;
      const centerY = height / 2;
      const clampedPercent = Math.min(90, Math.max(10, scrollPercent));
      const halfRatio = clampedPercent / 100 / 2;
      const verticalStartRatio = Math.max(0.05, 0.5 - halfRatio);
      const verticalEndRatio = Math.min(0.95, 0.5 + halfRatio);
      const horizontalStartRatio = Math.max(0.05, 0.5 - halfRatio);
      const horizontalEndRatio = Math.min(0.95, 0.5 + halfRatio);

      function computeSwipeCoords(): { fromX: number; fromY: number; toX: number; toY: number } {
        let fromX: number, fromY: number, toX: number, toY: number;
        switch (direction) {
          case 'up':
            fromX = toX = centerX;
            fromY = height * verticalStartRatio;
            toY = height * verticalEndRatio;
            break;
          case 'down':
            fromX = toX = centerX;
            fromY = height * verticalEndRatio;
            toY = height * verticalStartRatio;
            break;
          case 'left':
            fromY = toY = centerY;
            fromX = width * horizontalStartRatio;
            toX = width * horizontalEndRatio;
            break;
          case 'right':
            fromY = toY = centerY;
            fromX = width * horizontalEndRatio;
            toX = width * horizontalStartRatio;
            break;
        }
        // biome-ignore lint/style/noNonNullAssertion: all four coords are assigned in every switch case (direction is exhaustive)
        return { fromX: fromX!, fromY: fromY!, toX: toX!, toY: toY! };
      }

      // Reject empty string selector (empty string is falsy but user clearly intended a selector)
      if (args.selector !== undefined && args.selector.trim() === '') {
        return {
          success: false,
          error:
            'selector cannot be an empty string. Omit the selector parameter entirely for free-scroll mode.',
          errorCode: 'INVALID_SELECTOR',
        };
      }

      // Free-scroll mode (no selector given)
      if (!args.selector) {
        const count = Math.max(1, Math.round(args.scrollAmount ?? 1));
        const coords = computeSwipeCoords();
        for (let i = 0; i < count; i++) {
          // biome-ignore lint/performance/noAwaitInLoops: sequential scrolling required
          await adb.swipe(coords.fromX, coords.fromY, coords.toX, coords.toY, 300);
          if (i < count - 1) {
            await new Promise((resolve) => setTimeout(resolve, 300));
          }
        }
        return {
          success: true,
          message: `Scrolled ${count} time(s) in direction "${direction}"`,
          swipesPerformed: count,
          direction,
          serial: args.serial,
        };
      }

      const resolved = resolveSelector(args.selector);

      // Check if element is already visible
      bridge.clearCache();
      let elements = await bridge.findByXPath(resolved.xpath);

      if (elements.length > 0) {
        return {
          success: true,
          message: 'Element already visible',
          scrollsPerformed: 0,
          selectorType: resolved.type,
          element: {
            text: elements[0].node.text,
            resourceId: elements[0].node.resourceId,
            bounds: elements[0].node.bounds,
          },
        };
      }

      // Perform scrolls
      for (let i = 0; i < maxScrolls; i++) {
        const { fromX, fromY, toX, toY } = computeSwipeCoords();

        // biome-ignore lint/performance/noAwaitInLoops: sequential scrolling with element check
        await adb.swipe(fromX, fromY, toX, toY, 300);

        // Wait for UI to settle
        await new Promise((resolve) => setTimeout(resolve, 500));

        // Clear cache and check for element
        bridge.clearCache();
        elements = await bridge.findByXPath(resolved.xpath);

        if (elements.length > 0) {
          return {
            success: true,
            message: `Element found after ${i + 1} scroll(s)`,
            scrollsPerformed: i + 1,
            serial: args.serial,
            selectorType: resolved.type,
            element: {
              text: elements[0].node.text,
              resourceId: elements[0].node.resourceId,
              bounds: elements[0].node.bounds,
            },
          };
        }
      }

      return {
        success: false,
        error: `Element not found after ${maxScrolls} scrolls`,
        scrollsPerformed: maxScrolls,
        selectorType: resolved.type,
        resolvedXPath: resolved.xpath,
        hint:
          resolved.type === 'text'
            ? `No native element with text="${args.selector}" visible after scrolling. If the element is inside a WebView, use webview: true with a CSS selector or pw_eval with document.querySelector and scrollIntoView().`
            : `Element not found after ${maxScrolls} scrolls in direction="${direction}". Try increasing maxScrolls or scrolling in the opposite direction.`,
      };
    } catch (error: unknown) {
      const err = error as { message?: string };
      return {
        success: false,
        error: err.message || 'Failed to scroll to element',
      };
    }
  }
}
