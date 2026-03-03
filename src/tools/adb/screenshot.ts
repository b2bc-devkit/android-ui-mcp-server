/**
 * MCP Tool: adb_screenshot
 * Take a screenshot of the Android device
 */

import { getAdbClient } from '../../adb/adbClient.js';
import * as fs from 'fs';

export const screenshotTool = {
  name: 'adb_screenshot',
  description: 'Capture a screenshot of the connected Android device',
  inputSchema: {
    type: 'object' as const,
    properties: {
      outputPath: {
        type: 'string',
        description: 'Local path to save the screenshot (optional - uses temp directory if not provided)'
      },
      returnBase64: {
        type: 'boolean',
        description: 'Return the screenshot as base64 encoded string',
        default: false
      },
      serial: {
        type: 'string',
        description: 'Optional device serial to target when multiple Android devices are connected'
      }
    },
    required: []
  }
};

export interface ScreenshotArgs {
  outputPath?: string;
  returnBase64?: boolean;
  serial?: string;
}

export async function executeScreenshot(args: ScreenshotArgs): Promise<object> {
  const adb = getAdbClient(args.serial);
  
  try {
    const result = await adb.screenshot(args.outputPath);
    
    if (!result.success || !result.path) {
      return {
        success: false,
        error: result.error || 'Screenshot failed'
      };
    }
    
    const response: Record<string, unknown> = {
      success: true,
      message: 'Screenshot captured',
      path: result.path,
      serial: args.serial
    };
    
    if (args.returnBase64) {
      const imageBuffer = fs.readFileSync(result.path);
      response.base64 = imageBuffer.toString('base64');
      response.mimeType = 'image/png';
    }
    
    return response;
  } catch (error: unknown) {
    const err = error as { message?: string };
    return {
      success: false,
      error: err.message || 'Screenshot failed'
    };
  }
}
