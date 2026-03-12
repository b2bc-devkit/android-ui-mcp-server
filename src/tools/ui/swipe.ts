/**
 * MCP Tool: swipe
 * Perform swipe gesture on the Android device
 */

import { getUiAutomatorBridge } from '../../ui/uiAutomatorBridge.js';
import { isValidXPath } from '../../ui/selectorEngine.js';
import { getChromeDevToolsBridge } from '../../webview/chromeDevTools.js';

export const swipeTool = {
  name: 'ui_swipe',
  description: `Perform a swipe gesture on the Android device.

You can either:
1. Specify exact coordinates (fromX, fromY, toX, toY)
2. Specify a selector and direction to swipe from an element

Common use cases:
- Scroll down: swipe from bottom to top
- Scroll up: swipe from top to bottom
- Swipe left/right for navigation`,
  inputSchema: {
    type: 'object' as const,
    properties: {
      fromX: {
        type: 'number',
        description: 'Starting X coordinate (alias: startX)'
      },
      fromY: {
        type: 'number',
        description: 'Starting Y coordinate (alias: startY)'
      },
      toX: {
        type: 'number',
        description: 'Ending X coordinate (alias: endX)'
      },
      toY: {
        type: 'number',
        description: 'Ending Y coordinate (alias: endY)'
      },
      startX: {
        type: 'number',
        description: 'Starting X coordinate (alias for fromX)'
      },
      startY: {
        type: 'number',
        description: 'Starting Y coordinate (alias for fromY)'
      },
      endX: {
        type: 'number',
        description: 'Ending X coordinate (alias for toX)'
      },
      endY: {
        type: 'number',
        description: 'Ending Y coordinate (alias for toY)'
      },
      durationMs: {
        type: 'number',
        description: 'Duration of the swipe in milliseconds (default: 300)',
        default: 300
      },
      duration: {
        type: 'number',
        description: 'Alias for durationMs. Duration of the swipe in milliseconds (default: 300).',
        default: 300
      },
      selector: {
        type: 'string',
        description: 'XPath selector to swipe from element center (optional)'
      },
      direction: {
        type: 'string',
        enum: ['up', 'down', 'left', 'right'],
        description: 'Direction to swipe (required if using selector)'
      },
      distance: {
        type: 'number',
        description: 'Distance to swipe in pixels (default: 300)',
        default: 300
      }
    },
    required: []
  }
};

export interface SwipeArgs {
  fromX?: number;
  fromY?: number;
  toX?: number;
  toY?: number;
  startX?: number;
  startY?: number;
  endX?: number;
  endY?: number;
  durationMs?: number;
  duration?: number;
  selector?: string;
  direction?: 'up' | 'down' | 'left' | 'right';
  distance?: number;
}

export async function executeSwipe(args: SwipeArgs): Promise<object> {
  const bridge = getUiAutomatorBridge();
  
  try {
    // Detect active WebView connection and warn that pw_scroll may be more reliable
    let webviewWarning: string | undefined;
    try {
      const bridge = getChromeDevToolsBridge();
      if (bridge.isConnected()) {
        webviewWarning = 'A WebView session is active. If the swipe did not scroll web content, ' +
          'try pw_scroll / pw_scrollTo / pw_scrollIntoView instead — they use JavaScript scrollBy() ' +
          'and bypass CSS touch-action / pointer-events restrictions.';
      }
    } catch { /* no bridge available — fine */ }

    // Selector-based swipe
    if (args.selector) {
      if (!isValidXPath(args.selector)) {
        return {
          success: false,
          error: `Invalid XPath selector: ${args.selector}`
        };
      }
      
      if (!args.direction) {
        return {
          success: false,
          error: 'Direction is required when using selector'
        };
      }
      
      const result = await bridge.swipeOnElement(args.selector, args.direction, args.distance);
      
      if (!result.success) {
        return {
          success: false,
          error: result.error,
          selector: args.selector
        };
      }
      
      return {
        success: true,
        message: `Swiped ${args.direction} from element`,
        direction: args.direction,
        distance: args.distance || 300,
        ...(webviewWarning ? { webviewWarning } : {})
      };
    }
    
    // Resolve startX/startY/endX/endY aliases
    const fromX = args.fromX ?? args.startX;
    const fromY = args.fromY ?? args.startY;
    const toX = args.toX ?? args.endX;
    const toY = args.toY ?? args.endY;
    const effectiveDuration = args.durationMs ?? args.duration;

    // Coordinate-based swipe
    if (fromX === undefined || fromY === undefined ||
        toX === undefined || toY === undefined) {
      // If no coordinates, perform a default scroll gesture
      const screenSize = await bridge.getScreenSize();
      
      if (!screenSize) {
        return {
          success: false,
          error: 'Could not determine screen size. Please provide coordinates.'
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
          error: result.error
        };
      }
      
      return {
        success: true,
        message: 'Performed default scroll down gesture',
        from: { x: centerX, y: startY },
        to: { x: centerX, y: endY },
        ...(webviewWarning ? { webviewWarning } : {})
      };
    }
    
    const result = await bridge.swipe(fromX, fromY, toX, toY, effectiveDuration);

    if (!result.success) {
      return {
        success: false,
        error: result.error
      };
    }

    return {
      success: true,
      message: `Swiped from (${fromX}, ${fromY}) to (${toX}, ${toY})`,
      from: { x: fromX, y: fromY },
      to: { x: toX, y: toY },
      durationMs: effectiveDuration ?? 300,
      ...(webviewWarning ? { webviewWarning } : {})
    };
  } catch (error: unknown) {
    const err = error as { message?: string };
    return {
      success: false,
      error: err.message || 'Swipe failed'
    };
  }
}
