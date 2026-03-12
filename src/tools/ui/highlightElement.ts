/**
 * MCP Tool: ui_highlightElement
 * Draw a highlight overlay around an element for visual debugging
 */

import { getUiAutomatorBridge } from '../../ui/uiAutomatorBridge.js';
import { getAdbClient } from '../../adb/adbClient.js';
import { resolveSelector } from '../../ui/selectorEngine.js';
import sharp from 'sharp';
import * as fs from 'fs';
import * as os from 'os';
import * as path from 'path';

export const highlightElementTool = {
  name: 'ui_highlightElement',
  description: `Draw a highlight overlay around a UI element for visual debugging.
Returns a screenshot with the element highlighted (red rectangle).

Selector formats (all ui_* tools share the same format):
  plain text               - match by text, e.g. "Partition 1"
  @text:<val>              - explicit text match
  @id:<resource-id>        - resource-id match
  @desc:<contentDesc>      - content-desc match
  @class:<className>       - className match
  text=<val>               - Playwright-style text alias
  resourceId:<id>          - alias for @id:
  className:<class>        - alias for @class:
  contentDesc:<desc>       - alias for @desc:
  //xpath/expression       - raw XPath (starts with //)

Useful for:
- Debugging selectors
- Showing users which element will be clicked
- Visual confirmation of element location`,
  inputSchema: {
    type: 'object' as const,
    properties: {
      selector: {
        type: 'string',
        description: 'Selector to find the element. Supports: plain text, text=val, @text:val, @id:resourceId, @class:className, @desc:contentDesc, resourceId:id, className:cls, contentDesc:desc, or XPath (//...).'
      },
      color: {
        type: 'string',
        description: 'Highlight color (default: red). Options: red, green, blue, yellow'
      },
      lineWidth: {
        type: 'number',
        description: 'Border line width in pixels (default: 4)'
      },
      serial: {
        type: 'string',
        description: 'Optional device serial to target when multiple Android devices are connected'
      }
    },
    required: ['selector']
  }
};

export interface HighlightElementArgs {
  selector: string;
  color?: string;
  lineWidth?: number;
  serial?: string;
}

const COLORS: Record<string, { r: number; g: number; b: number }> = {
  red: { r: 255, g: 0, b: 0 },
  green: { r: 0, g: 255, b: 0 },
  blue: { r: 0, g: 0, b: 255 },
  yellow: { r: 255, g: 255, b: 0 }
};

export async function executeHighlightElement(args: HighlightElementArgs): Promise<object> {
  if (!args.selector || typeof args.selector !== 'string') {
    return {
      success: false,
      error: 'selector must be a non-empty string',
      hint: 'Selector examples: "//node[@text=\'Login\']" , "@id:com.example:id/button", "@desc:Submit", "Login"',
      errorCode: 'INVALID_SELECTOR_TYPE'
    };
  }

  const bridge = getUiAutomatorBridge();
  const adb = getAdbClient(args.serial);
  const color = COLORS[args.color || 'red'] || COLORS.red;
  const lineWidth = args.lineWidth || 4;
  
  try {
    const resolved = resolveSelector(args.selector);
    
    // Find all matching elements
    const elements = await bridge.findByXPath(resolved.xpath);
    
    if (elements.length === 0) {
      return {
        success: false,
        error: `No element found matching: ${args.selector}`,
        selectorType: resolved.type,
        resolvedXPath: resolved.xpath
      };
    }
    
    // Take full screenshot
    const screenshotPath = path.join(os.tmpdir(), `screenshot_${Date.now()}.png`);
    const result = await adb.screenshot(screenshotPath);
    
    if (!result.success || !result.path) {
      return {
        success: false,
        error: result.error || 'Failed to take screenshot'
      };
    }
    
    // Get image metadata
    const image = sharp(screenshotPath);
    const metadata = await image.metadata();
    const imgWidth = metadata.width || 1080;
    const imgHeight = metadata.height || 1920;
    
    // Create SVG overlay with highlight rectangles
    const rects = elements.map(el => {
      const bounds = el.node.bounds;
      if (!bounds) return '';
      
      return `<rect 
        x="${bounds.left}" 
        y="${bounds.top}" 
        width="${bounds.right - bounds.left}" 
        height="${bounds.bottom - bounds.top}" 
        fill="none" 
        stroke="rgb(${color.r},${color.g},${color.b})" 
        stroke-width="${lineWidth}"
      />`;
    }).join('\n');
    
    const svgOverlay = Buffer.from(`
      <svg width="${imgWidth}" height="${imgHeight}">
        ${rects}
      </svg>
    `);
    
    // Composite the overlay onto the screenshot
    const highlightedBuffer = await sharp(screenshotPath)
      .composite([{
        input: svgOverlay,
        top: 0,
        left: 0
      }])
      .png()
      .toBuffer();
    
    // Clean up temp file
    try {
      fs.unlinkSync(screenshotPath);
    } catch {
      // Ignore
    }
    
    return {
      success: true,
      base64: highlightedBuffer.toString('base64'),
      mimeType: 'image/png',
      elementsHighlighted: elements.length,
      serial: args.serial,
      elements: elements.map(el => ({
        text: el.node.text,
        resourceId: el.node.resourceId,
        className: el.node.className,
        bounds: el.node.bounds
      }))
    };
  } catch (error: unknown) {
    const err = error as { message?: string };
    return {
      success: false,
      error: err.message || 'Failed to highlight element'
    };
  }
}
