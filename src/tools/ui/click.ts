/**
 * MCP Tool: click
 * Click on an element by XPath selector
 */

import { getUiAutomatorBridge } from '../../ui/uiAutomatorBridge.js';
import { isValidXPath, XPathPatterns } from '../../ui/selectorEngine.js';

export const clickTool = {
  name: 'ui_click',
  description: `Click on a UI element on the Android device. Use XPath selector to identify the element.

Common XPath patterns:
- By text: //node[@text='Button Text']
- By resource ID: //node[@resource-id='com.example:id/button']
- By class: //node[@class='android.widget.Button']
- By content description: //node[@content-desc='Menu']
- Combined: //node[@class='android.widget.Button' and @text='OK']
- Contains text: //node[contains(@text, 'Hello')]`,
  inputSchema: {
    type: 'object' as const,
    properties: {
      selector: {
        type: 'string',
        description: 'XPath selector to find the element to click'
      },
      x: {
        type: 'number',
        description: 'X coordinate for direct tap (optional, use instead of selector)'
      },
      y: {
        type: 'number',
        description: 'Y coordinate for direct tap (optional, use instead of selector)'
      }
    },
    required: []
  }
};

export interface ClickArgs {
  selector?: string;
  x?: number;
  y?: number;
}

export async function executeClick(args: ClickArgs): Promise<object> {
  const bridge = getUiAutomatorBridge();
  
  try {
    // Direct coordinates tap
    if (args.x !== undefined && args.y !== undefined) {
      const result = await bridge.clickAt(args.x, args.y);
      
      if (!result.success) {
        return {
          success: false,
          error: result.error
        };
      }
      
      return {
        success: true,
        message: `Tapped at coordinates (${args.x}, ${args.y})`,
        x: args.x,
        y: args.y
      };
    }
    
    // Selector-based click
    if (!args.selector) {
      return {
        success: false,
        error: 'Either selector or x/y coordinates must be provided'
      };
    }
    
    if (!isValidXPath(args.selector)) {
      return {
        success: false,
        error: `Invalid XPath selector: ${args.selector}`,
        hint: 'Use XPath syntax like: //node[@text="Button"]'
      };
    }
    
    const result = await bridge.click(args.selector);
    
    if (!result.success) {
      return {
        success: false,
        error: result.error,
        selector: args.selector
      };
    }
    
    return {
      success: true,
      message: `Clicked on element at (${result.x}, ${result.y})`,
      x: result.x,
      y: result.y,
      element: result.element ? {
        text: result.element.text,
        resourceId: result.element.resourceId,
        className: result.element.className,
        contentDesc: result.element.contentDesc
      } : undefined
    };
  } catch (error: unknown) {
    const err = error as { message?: string };
    return {
      success: false,
      error: err.message || 'Click failed'
    };
  }
}
