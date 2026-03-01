/**
 * MCP Tool: ui_waitForElement
 * Wait for an element to appear on screen
 */

import { getUiAutomatorBridge } from '../../ui/uiAutomatorBridge.js';
import { isValidXPath } from '../../ui/selectorEngine.js';

export const waitForElementTool = {
  name: 'ui_waitForElement',
  description: `Wait for a UI element to appear on the screen. Useful for waiting after navigation or loading.

Returns the element info once it appears, or an error if timeout is reached.`,
  inputSchema: {
    type: 'object' as const,
    properties: {
      selector: {
        type: 'string',
        description: 'XPath selector to wait for'
      },
      timeoutMs: {
        type: 'number',
        description: 'Maximum time to wait in milliseconds (default: 10000)',
        default: 10000
      }
    },
    required: ['selector']
  }
};

export interface WaitForElementArgs {
  selector: string;
  timeoutMs?: number;
}

export async function executeWaitForElement(args: WaitForElementArgs): Promise<object> {
  const bridge = getUiAutomatorBridge();
  
  try {
    if (!args.selector) {
      return {
        success: false,
        error: 'Selector is required'
      };
    }
    
    if (!isValidXPath(args.selector)) {
      return {
        success: false,
        error: `Invalid XPath selector: ${args.selector}`
      };
    }
    
    const element = await bridge.waitForElement(args.selector, args.timeoutMs);
    
    if (!element) {
      return {
        success: false,
        error: `Element not found within timeout: ${args.selector}`,
        timeoutMs: args.timeoutMs || 10000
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
        center: element.node.center
      }
    };
  } catch (error: unknown) {
    const err = error as { message?: string };
    return {
      success: false,
      error: err.message || 'Wait for element failed'
    };
  }
}
