/**
 * MCP Tool: ui_findElements
 * Find multiple elements matching a selector
 */

import { getUiAutomatorBridge } from '../../ui/uiAutomatorBridge.js';
import { isValidXPath } from '../../ui/selectorEngine.js';

export const findElementsTool = {
  name: 'ui_findElements',
  description: `Find all UI elements matching an XPath selector. Returns a list of matching elements with their properties.

Useful for:
- Finding all buttons on screen
- Locating multiple list items
- Checking if elements exist`,
  inputSchema: {
    type: 'object' as const,
    properties: {
      selector: {
        type: 'string',
        description: 'XPath selector to find elements'
      },
      limit: {
        type: 'number',
        description: 'Maximum number of elements to return (default: 50)',
        default: 50
      }
    },
    required: ['selector']
  }
};

export interface FindElementsArgs {
  selector: string;
  limit?: number;
}

export async function executeFindElements(args: FindElementsArgs): Promise<object> {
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
    
    // Clear cache to get fresh state
    bridge.clearCache();
    
    const elements = await bridge.findByXPath(args.selector);
    const limit = args.limit || 50;
    const limitedElements = elements.slice(0, limit);
    
    return {
      success: true,
      count: elements.length,
      returned: limitedElements.length,
      elements: limitedElements.map((el, index) => ({
        index,
        text: el.node.text,
        resourceId: el.node.resourceId,
        className: el.node.className,
        contentDesc: el.node.contentDesc,
        bounds: el.node.bounds,
        center: el.node.center,
        clickable: el.node.clickable,
        enabled: el.node.enabled
      }))
    };
  } catch (error: unknown) {
    const err = error as { message?: string };
    return {
      success: false,
      error: err.message || 'Find elements failed'
    };
  }
}
