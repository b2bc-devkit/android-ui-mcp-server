/**
 * MCP Tool: ui_scrollTo
 * Scroll until an element becomes visible
 */

import { getUiAutomatorBridge } from '../../ui/uiAutomatorBridge.js';
import { getAdbClient } from '../../adb/adbClient.js';
import { isValidXPath } from '../../ui/selectorEngine.js';

export const scrollToTool = {
  name: 'ui_scrollTo',
  description: `Scroll until an element matching the selector becomes visible.

The tool will:
1. Check if element is already visible
2. If not, perform swipes in specified direction
3. After each swipe, check for the element
4. Stop when element is found or max attempts reached

Useful for:
- Finding items in long lists
- Scrolling to specific settings
- Navigating feeds`,
  inputSchema: {
    type: 'object' as const,
    properties: {
      selector: {
        type: 'string',
        description: 'XPath selector for the element to find'
      },
      direction: {
        type: 'string',
        enum: ['up', 'down', 'left', 'right'],
        description: 'Direction to scroll (default: down)'
      },
      maxScrolls: {
        type: 'number',
        description: 'Maximum number of scroll attempts (default: 10)'
      },
      scrollPercent: {
        type: 'number',
        description: 'Percentage of screen to scroll each time (default: 50)'
      },
      serial: {
        type: 'string',
        description: 'Optional device serial to target when multiple Android devices are connected'
      }
    },
    required: ['selector']
  }
};

export interface ScrollToArgs {
  selector: string;
  direction?: 'up' | 'down' | 'left' | 'right';
  maxScrolls?: number;
  scrollPercent?: number;
  serial?: string;
}

export async function executeScrollTo(args: ScrollToArgs): Promise<object> {
  const bridge = getUiAutomatorBridge();
  const adb = getAdbClient(args.serial);
  const direction = args.direction || 'down';
  const maxScrolls = args.maxScrolls || 10;
  const scrollPercent = args.scrollPercent || 50;
  
  try {
    if (!isValidXPath(args.selector)) {
      return {
        success: false,
        error: `Invalid XPath selector: ${args.selector}`
      };
    }
    
    // Get screen size
    const screenSize = await adb.getScreenSize();
    if (!screenSize) {
      return {
        success: false,
        error: 'Could not get screen size'
      };
    }
    
    const { width, height } = screenSize;
    const centerX = width / 2;
    const centerY = height / 2;
    const clampedPercent = Math.min(90, Math.max(10, scrollPercent));
    const halfRatio = (clampedPercent / 100) / 2;
    const verticalStartRatio = Math.max(0.05, 0.5 - halfRatio);
    const verticalEndRatio = Math.min(0.95, 0.5 + halfRatio);
    const horizontalStartRatio = Math.max(0.05, 0.5 - halfRatio);
    const horizontalEndRatio = Math.min(0.95, 0.5 + halfRatio);
    
    // Check if element is already visible
    bridge.clearCache();
    let elements = await bridge.findByXPath(args.selector);
    
    if (elements.length > 0) {
      return {
        success: true,
        message: 'Element already visible',
        scrollsPerformed: 0,
        element: {
          text: elements[0].node.text,
          resourceId: elements[0].node.resourceId,
          bounds: elements[0].node.bounds
        }
      };
    }
    
    // Perform scrolls
    for (let i = 0; i < maxScrolls; i++) {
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
      
      await adb.swipe(fromX, fromY, toX, toY, 300);
      
      // Wait for UI to settle
      await new Promise(resolve => setTimeout(resolve, 500));
      
      // Clear cache and check for element
      bridge.clearCache();
      elements = await bridge.findByXPath(args.selector);
      
      if (elements.length > 0) {
        return {
          success: true,
          message: `Element found after ${i + 1} scroll(s)`,
          scrollsPerformed: i + 1,
          serial: args.serial,
          element: {
            text: elements[0].node.text,
            resourceId: elements[0].node.resourceId,
            bounds: elements[0].node.bounds
          }
        };
      }
    }
    
    return {
      success: false,
      error: `Element not found after ${maxScrolls} scrolls`,
      scrollsPerformed: maxScrolls
    };
  } catch (error: unknown) {
    const err = error as { message?: string };
    return {
      success: false,
      error: err.message || 'Failed to scroll to element'
    };
  }
}
