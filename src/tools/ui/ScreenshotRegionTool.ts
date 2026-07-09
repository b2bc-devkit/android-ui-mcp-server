/**
 * MCP Tool: ui_screenshotRegion
 * Capture a specific region of the Android device screen.
 */

// biome-ignore lint/performance/noNamespaceImport: Node.js built-in module
import * as fs from 'node:fs';
import { getAdbClient } from '../../adb/adbClient.js';
import type { McpTool } from '../McpTool.js';

export interface ScreenshotRegionArgs {
  /** Left edge of the region in pixels. */
  x: number;
  /** Top edge of the region in pixels. */
  y: number;
  /** Width of the region in pixels. */
  width: number;
  /** Height of the region in pixels. */
  height: number;
  /** Optional device serial when multiple devices are connected. */
  serial?: string;
}

/**
 * Implements the `ui_screenshotRegion` MCP tool.
 * Captures a specific rectangular region of the Android device screen by taking a full screenshot and cropping it.
 */
export class ScreenshotRegionTool implements McpTool {
  readonly name = 'ui_screenshotRegion';
  readonly description = `Capture a specific rectangular region of the Android device screen.

Takes a full screenshot and crops it to the specified region.
Returns the cropped image as a base64-encoded PNG.

Useful for:
- Capturing just a specific UI element or area
- Reducing data size when only a portion of the screen is needed
- Visual debugging of specific UI regions`;
  readonly inputSchema = {
    type: 'object' as const,
    properties: {
      x: {
        type: 'number',
        description: 'Left edge of the region in pixels',
      },
      y: {
        type: 'number',
        description: 'Top edge of the region in pixels',
      },
      width: {
        type: 'number',
        description: 'Width of the region in pixels',
      },
      height: {
        type: 'number',
        description: 'Height of the region in pixels',
      },
      serial: {
        type: 'string',
        description: 'Optional device serial when multiple devices are connected',
      },
    },
    required: ['x', 'y', 'width', 'height'],
  };

  /**
   * MCP entry point — delegates to {@link executeScreenshotRegion}.
   * @param args - Raw arguments from the MCP client (validated against inputSchema).
   * @returns Tool result object with `success` boolean and data/error.
   */
  async execute(args: Record<string, unknown>): Promise<object> {
    return this.executeScreenshotRegion(args as unknown as ScreenshotRegionArgs);
  }

  /**
   * Captures a rectangular region of the device screen by taking a full screenshot and cropping it with sharp.
   * Clips the region to screen bounds and reports if clipping occurred.
   * @param args - Typed screenshot-region arguments.
   * @returns Cropped region as base64 PNG or error.
   */
  async executeScreenshotRegion(args: ScreenshotRegionArgs): Promise<object> {
    const adb = getAdbClient(args.serial);

    if (args.width <= 0 || args.height <= 0) {
      return {
        success: false,
        error: 'width and height must be positive integers',
        errorCode: 'INVALID_ARGS',
      };
    }

    if (args.x < 0 || args.y < 0) {
      return {
        success: false,
        error: 'x and y must be non-negative',
        errorCode: 'INVALID_ARGS',
      };
    }

    let screenshotPath: string | undefined;
    try {
      const screenshotResult = await adb.screenshot();
      if (!screenshotResult.success || !screenshotResult.path) {
        return {
          success: false,
          error: screenshotResult.error || 'Failed to take screenshot',
          errorCode: 'SCREENSHOT_FAILED',
        };
      }
      screenshotPath = screenshotResult.path;

      const sharpModule = await import('sharp');
      const sharp = sharpModule.default;
      const image = sharp(screenshotPath);
      const metadata = await image.metadata();
      const imgWidth = metadata.width ?? 0;
      const imgHeight = metadata.height ?? 0;

      const left = Math.max(0, Math.round(args.x));
      const top = Math.max(0, Math.round(args.y));
      const cropWidth = Math.min(Math.round(args.width), imgWidth - left);
      const cropHeight = Math.min(Math.round(args.height), imgHeight - top);

      if (cropWidth <= 0 || cropHeight <= 0) {
        return {
          success: false,
          error: `Region [${left},${top},${cropWidth}x${cropHeight}] is outside the screen bounds (${imgWidth}x${imgHeight})`,
          errorCode: 'REGION_OUT_OF_BOUNDS',
          screenWidth: imgWidth,
          screenHeight: imgHeight,
        };
      }

      const croppedBuffer = await image
        .extract({ left, top, width: cropWidth, height: cropHeight })
        .png()
        .toBuffer();

      const base64 = croppedBuffer.toString('base64');

      const requestedRegion = {
        x: Math.round(args.x),
        y: Math.round(args.y),
        width: Math.round(args.width),
        height: Math.round(args.height),
      };
      const actualRegion = { x: left, y: top, width: cropWidth, height: cropHeight };
      const wasClipped =
        actualRegion.x !== requestedRegion.x ||
        actualRegion.y !== requestedRegion.y ||
        actualRegion.width !== requestedRegion.width ||
        actualRegion.height !== requestedRegion.height;

      return {
        success: true,
        base64,
        mimeType: 'image/png',
        region: actualRegion,
        screenSize: { width: imgWidth, height: imgHeight },
        ...(wasClipped ? { clipped: true, requestedRegion, actualRegion } : {}),
      };
    } catch (error) {
      return {
        success: false,
        // biome-ignore lint/nursery/noBaseToString: String() on unknown error is intentional
        error: error instanceof Error ? error.message : String(error),
        errorCode: 'UNEXPECTED_ERROR',
      };
    } finally {
      if (screenshotPath) {
        try {
          fs.unlinkSync(screenshotPath);
        } catch {
          /* ignore cleanup errors */
        }
      }
    }
  }
}
