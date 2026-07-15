/**
 * MCP Tool: swipe
 * Perform swipe gesture on the Android device
 */

import { isValidXPath } from '../../ui/selectorEngine.js';
import { getUiAutomatorBridge } from '../../ui/uiAutomatorBridge.js';
import { getChromeDevToolsBridge } from '../../webview/chromeDevTools.js';
import type { McpTool } from '../McpTool.js';

export interface SwipeArgs {
  /** Starting X coordinate (alias: startX). */
  fromX?: number;
  /** Starting Y coordinate (alias: startY). */
  fromY?: number;
  /** Ending X coordinate (alias: endX). */
  toX?: number;
  /** Ending Y coordinate (alias: endY). */
  toY?: number;
  /** Starting X coordinate (alias for fromX). */
  startX?: number;
  /** Starting Y coordinate (alias for fromY). */
  startY?: number;
  /** Ending X coordinate (alias for toX). */
  endX?: number;
  /** Ending Y coordinate (alias for toY). */
  endY?: number;
  /** Duration of the swipe in milliseconds (default: 300). */
  durationMs?: number;
  /** Alias for durationMs. Duration of the swipe in milliseconds (default: 300). */
  duration?: number;
  /** XPath selector to swipe from an element center (optional). */
  selector?: string;
  /** Direction to swipe (required if using selector). */
  direction?: 'up' | 'down' | 'left' | 'right';
  /** Distance to swipe in pixels (default: 300). */
  distance?: number;
}

/**
 * Implements the `ui_swipe` MCP tool.
 * Performs a swipe gesture on the Android device — either by exact coordinates or from an element in a given direction.
 */
export class SwipeTool implements McpTool {
  readonly name = 'ui_swipe';
  readonly description = `Perform a swipe gesture on the Android device.

You can either:
1. Specify exact coordinates (fromX, fromY, toX, toY)
2. Specify a selector and direction to swipe from an element

Common use cases:
- Scroll down: swipe from bottom to top
- Scroll up: swipe from top to bottom
- Swipe left/right for navigation`;
  readonly inputSchema = {
    type: 'object' as const,
    properties: {
      fromX: {
        type: 'number',
        description: 'Starting X coordinate (alias: startX)',
      },
      fromY: {
        type: 'number',
        description: 'Starting Y coordinate (alias: startY)',
      },
      toX: {
        type: 'number',
        description: 'Ending X coordinate (alias: endX)',
      },
      toY: {
        type: 'number',
        description: 'Ending Y coordinate (alias: endY)',
      },
      startX: {
        type: 'number',
        description: 'Starting X coordinate (alias for fromX)',
      },
      startY: {
        type: 'number',
        description: 'Starting Y coordinate (alias for fromY)',
      },
      endX: {
        type: 'number',
        description: 'Ending X coordinate (alias for toX)',
      },
      endY: {
        type: 'number',
        description: 'Ending Y coordinate (alias for toY)',
      },
      durationMs: {
        type: 'number',
        description: 'Duration of the swipe in milliseconds (default: 300)',
        default: 300,
      },
      duration: {
        type: 'number',
        description: 'Alias for durationMs. Duration of the swipe in milliseconds (default: 300).',
        default: 300,
      },
      selector: {
        type: 'string',
        description: 'XPath selector to swipe from element center (optional)',
      },
      direction: {
        type: 'string',
        enum: ['up', 'down', 'left', 'right'],
        description: 'Direction to swipe (required if using selector)',
      },
      distance: {
        type: 'number',
        description: 'Distance to swipe in pixels (default: 300)',
        default: 300,
      },
    },
    required: [],
  };

  /**
   * MCP entry point — delegates to {@link executeSwipe}.
   * @param args - Raw arguments from the MCP client (validated against inputSchema).
   * @returns Tool result object with `success` boolean and data/error.
   */
  async execute(args: Record<string, unknown>): Promise<object> {
    return this.executeSwipe(args as unknown as SwipeArgs);
  }

  /**
   * Performs the swipe gesture on the device — by coordinates, from an element, or a default scroll.
   * @param args - Typed swipe arguments.
   * @returns Swipe result or error.
   */
  // biome-ignore lint/complexity/noExcessiveCognitiveComplexity: swipe with webview warning, selector-based and coordinate-based modes
  async executeSwipe(args: SwipeArgs): Promise<object> {
    const bridge = getUiAutomatorBridge();

    try {
      // Detect active WebView connection and warn that pw_scroll may be more reliable
      let webviewWarning: string | undefined;
      try {
        const cdpBridge = getChromeDevToolsBridge();
        if (cdpBridge.isConnected()) {
          webviewWarning =
            'A WebView session is active. If the swipe did not scroll web content, ' +
            'try pw_scroll / pw_scrollTo / pw_scrollIntoView instead — they use JavaScript scrollBy() ' +
            'and bypass CSS touch-action / pointer-events restrictions.';
        }
      } catch {
        /* no bridge available — fine */
      }

      // Selector-based swipe
      if (args.selector) {
        if (!isValidXPath(args.selector)) {
          return {
            success: false,
            error: `Invalid XPath selector: ${args.selector}`,
          };
        }

        if (!args.direction) {
          return {
            success: false,
            error: 'Direction is required when using selector',
          };
        }

        const result = await bridge.swipeOnElement(args.selector, args.direction, args.distance);

        if (!result.success) {
          return {
            success: false,
            error: result.error,
            selector: args.selector,
          };
        }

        return {
          success: true,
          message: `Swiped ${args.direction} from element`,
          direction: args.direction,
          distance: args.distance || 300,
          ...(webviewWarning ? { webviewWarning } : {}),
        };
      }

      // Resolve startX/startY/endX/endY aliases
      const fromX = args.fromX ?? args.startX;
      const fromY = args.fromY ?? args.startY;
      const toX = args.toX ?? args.endX;
      const toY = args.toY ?? args.endY;
      const effectiveDuration = args.durationMs ?? args.duration;

      // Coordinate-based swipe
      if (fromX === undefined || fromY === undefined || toX === undefined || toY === undefined) {
        // If no coordinates, perform a default scroll gesture
        const screenSize = await bridge.getScreenSize();

        if (!screenSize) {
          return {
            success: false,
            error: 'Could not determine screen size. Please provide coordinates.',
          };
        }

        // Default to scroll down (swipe from bottom to top)
        const centerX = Math.round(screenSize.width / 2);
        const startY = Math.round(screenSize.height * 0.7);
        const endY = Math.round(screenSize.height * 0.3);

        const result = await bridge.swipe(centerX, startY, centerX, endY, effectiveDuration);

        if (!result.success) {
          return {
            success: false,
            error: result.error,
          };
        }

        return {
          success: true,
          message: 'Performed default scroll down gesture',
          from: { x: centerX, y: startY },
          to: { x: centerX, y: endY },
          ...(webviewWarning ? { webviewWarning } : {}),
        };
      }

      const result = await bridge.swipe(fromX, fromY, toX, toY, effectiveDuration);

      if (!result.success) {
        return {
          success: false,
          error: result.error,
        };
      }

      return {
        success: true,
        message: `Swiped from (${fromX}, ${fromY}) to (${toX}, ${toY})`,
        from: { x: fromX, y: fromY },
        to: { x: toX, y: toY },
        durationMs: effectiveDuration ?? 300,
        ...(webviewWarning ? { webviewWarning } : {}),
      };
    } catch (error: unknown) {
      const err = error as { message?: string };
      return {
        success: false,
        error: err.message || 'Swipe failed',
      };
    }
  }
}
