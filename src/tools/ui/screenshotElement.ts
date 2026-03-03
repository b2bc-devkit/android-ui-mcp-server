/**
 * MCP Tool: ui_screenshotElement
 * Take a screenshot of a specific UI element
 */

import { getUiAutomatorBridge } from '../../ui/uiAutomatorBridge.js';
import { getAdbClient } from '../../adb/adbClient.js';
import { isValidXPath } from '../../ui/selectorEngine.js';
import sharp from 'sharp';
import * as fs from 'fs';
import * as os from 'os';
import * as path from 'path';

export const screenshotElementTool = {
  name: 'ui_screenshotElement',
  description: `Take a screenshot of a specific UI element identified by XPath selector.
Returns the cropped image as base64 PNG.

Useful for:
- AI visual analysis of specific elements
- UI comparison and regression testing
- Capturing element state for documentation`,
  inputSchema: {
    type: 'object' as const,
    properties: {
      selector: {
        type: 'string',
        description: 'XPath selector to find the element'
      },
      padding: {
        type: 'number',
        description: 'Padding around the element in pixels (default: 0)'
      },
      serial: {
        type: 'string',
        description: 'Optional device serial to target when multiple Android devices are connected'
      }
    },
    required: ['selector']
  }
};

export interface ScreenshotElementArgs {
  selector: string;
  padding?: number;
  serial?: string;
}

export async function executeScreenshotElement(args: ScreenshotElementArgs): Promise<object> {
  const bridge = getUiAutomatorBridge();
  const adb = getAdbClient(args.serial);
  const padding = args.padding || 0;
  
  try {
    if (!isValidXPath(args.selector)) {
      return {
        success: false,
        error: `Invalid XPath selector: ${args.selector}`
      };
    }
    
    // Find the element
    const elements = await bridge.findByXPath(args.selector);
    
    if (elements.length === 0) {
      return {
        success: false,
        error: `No element found matching: ${args.selector}`
      };
    }
    
    const element = elements[0];
    const bounds = element.node.bounds;
    
    if (!bounds) {
      return {
        success: false,
        error: 'Element has no bounds'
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
    
    // Calculate crop region with padding
    const left = Math.max(0, bounds.left - padding);
    const top = Math.max(0, bounds.top - padding);
    const width = bounds.right - bounds.left + padding * 2;
    const height = bounds.bottom - bounds.top + padding * 2;
    
    // Crop the image using sharp
    const croppedBuffer = await sharp(screenshotPath)
      .extract({
        left: Math.round(left),
        top: Math.round(top),
        width: Math.round(width),
        height: Math.round(height)
      })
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
      base64: croppedBuffer.toString('base64'),
      mimeType: 'image/png',
      serial: args.serial,
      bounds: {
        left,
        top,
        right: left + width,
        bottom: top + height,
        width,
        height
      },
      element: {
        text: element.node.text,
        resourceId: element.node.resourceId,
        className: element.node.className,
        contentDesc: element.node.contentDesc
      }
    };
  } catch (error: unknown) {
    const err = error as { message?: string };
    return {
      success: false,
      error: err.message || 'Failed to capture element screenshot'
    };
  }
}
