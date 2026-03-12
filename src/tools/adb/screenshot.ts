/**
 * MCP Tool: adb_screenshot
 * Take a screenshot of the Android device, with optional region crop.
 */

import { getAdbClient } from '../../adb/adbClient.js';
import sharp from 'sharp';
import * as fs from 'fs';

export const screenshotTool = {
  name: 'adb_screenshot',
  description: 'Capture a screenshot of the connected Android device. Always returns base64-encoded PNG. Optionally crops to a region.',
  inputSchema: {
    type: 'object' as const,
    properties: {
      outputPath: {
        type: 'string',
        description: 'Local path to save the screenshot (optional - uses temp directory if not provided)'
      },
      region: {
        type: 'object',
        description: 'Crop to a specific screen region (pixels). If omitted, returns the full screen.',
        properties: {
          x: { type: 'number', description: 'Left edge of the region in pixels' },
          y: { type: 'number', description: 'Top edge of the region in pixels' },
          width: { type: 'number', description: 'Width of the region in pixels' },
          height: { type: 'number', description: 'Height of the region in pixels' }
        },
        required: ['x', 'y', 'width', 'height']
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
  region?: { x: number; y: number; width: number; height: number };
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

    let imageBuffer: Buffer = fs.readFileSync(result.path);

    if (args.region) {
      const { x, y, width, height } = args.region;

      if (width <= 0 || height <= 0) {
        return { success: false, error: 'region width and height must be positive', errorCode: 'INVALID_ARGS' };
      }
      if (x < 0 || y < 0) {
        return { success: false, error: 'region x and y must be non-negative', errorCode: 'INVALID_ARGS' };
      }

      imageBuffer = await sharp(imageBuffer)
        .extract({ left: Math.round(x), top: Math.round(y), width: Math.round(width), height: Math.round(height) })
        .png()
        .toBuffer();
    }

    const response: Record<string, unknown> = {
      success: true,
      message: args.region ? 'Screenshot captured (cropped region)' : 'Screenshot captured',
      path: result.path,
      base64: imageBuffer.toString('base64'),
      mimeType: 'image/png',
      serial: args.serial,
      coordinateSystem: 'device-pixels'
    };

    // Query display density for coordinate-system documentation
    try {
      const [wmDensityResult, physicalDensityResult] = await Promise.all([
        adb.shell('wm density'),
        adb.shell('getprop ro.sf.lcd_density')
      ]);
      if (wmDensityResult.success) {
        const match = wmDensityResult.output?.match(/(\d+)/);
        if (match) response.density = parseInt(match[1], 10);
      }
      if (physicalDensityResult.success) {
        const match = physicalDensityResult.output?.match(/(\d+)/);
        if (match) response.physicalDensity = parseInt(match[1], 10);
      }
    } catch {
      // Non-critical: omit density fields if unavailable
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
