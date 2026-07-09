/**
 * MCP Tool: adb_screenshot
 * Take a screenshot of the Android device, with optional region crop.
 */

// biome-ignore lint/performance/noNamespaceImport: Node.js built-in module
import * as fs from 'node:fs';
import { getAdbClient } from '../../adb/adbClient.js';
import type { McpTool } from '../McpTool.js';

const DENSITY_NUMBER_RE = /(\d+)/;

export interface ScreenshotArgs {
  /** Local path to save the screenshot (optional — uses temp directory if not provided). */
  outputPath?: string;
  /** Crop to a specific screen region in pixels. If omitted, returns the full screen. */
  region?: { x: number; y: number; width: number; height: number };
  /** JPEG quality 1-100. When provided, response is encoded as JPEG. */
  quality?: number;
  /** Optional output scale factor (e.g. 0.5 produces half-size image). */
  scale?: number;
  /** Optional device serial to target when multiple Android devices are connected. */
  serial?: string;
}

/**
 * Implements the `adb_screenshot` MCP tool.
 * Captures a screenshot of the connected Android device with optional region crop and scaling.
 */
export class ScreenshotTool implements McpTool {
  readonly name = 'adb_screenshot';
  readonly description =
    'Capture a screenshot of the connected Android device. Returns base64 image data (PNG by default, JPEG when quality is provided). Supports optional crop region and scaling.';
  readonly inputSchema = {
    type: 'object' as const,
    properties: {
      outputPath: {
        type: 'string',
        description:
          'Local path to save the screenshot (optional - uses temp directory if not provided)',
      },
      region: {
        type: 'object',
        description:
          'Crop to a specific screen region (pixels). If omitted, returns the full screen.',
        properties: {
          x: { type: 'number', description: 'Left edge of the region in pixels' },
          y: { type: 'number', description: 'Top edge of the region in pixels' },
          width: { type: 'number', description: 'Width of the region in pixels' },
          height: { type: 'number', description: 'Height of the region in pixels' },
        },
        required: ['x', 'y', 'width', 'height'],
      },
      quality: {
        type: 'number',
        description:
          'JPEG quality 1-100. When provided, response is encoded as JPEG with this quality.',
      },
      scale: {
        type: 'number',
        description: 'Optional output scale factor. Example: 0.5 produces half-size image.',
      },
      serial: {
        type: 'string',
        description: 'Optional device serial to target when multiple Android devices are connected',
      },
    },
    required: [],
  };

  /**
   * MCP entry point — delegates to {@link executeScreenshot}.
   * @param args - Raw arguments from the MCP client (validated against inputSchema).
   * @returns Tool result object with `success` boolean and data/error.
   */
  async execute(args: Record<string, unknown>): Promise<object> {
    return this.executeScreenshot(args as unknown as ScreenshotArgs);
  }

  /**
   * Captures a screenshot from the connected device with optional crop, scale, and JPEG encoding.
   * Queries display density for coordinate-system documentation after capture.
   * @param args - Typed screenshot arguments.
   * @returns `{ success, base64, mimeType, ... }` on success, `{ success: false, error }` on failure.
   */
  // biome-ignore lint/complexity/noExcessiveCognitiveComplexity: screenshot capture with region crop, JPEG encoding, and density query
  async executeScreenshot(args: ScreenshotArgs): Promise<object> {
    const adb = getAdbClient(args.serial);

    try {
      const result = await adb.screenshot(args.outputPath);

      if (!result.success || !result.path) {
        return {
          success: false,
          error: result.error || 'Screenshot failed',
        };
      }

      let imageBuffer: Buffer = fs.readFileSync(result.path);
      const sharpModule = await import('sharp');
      const sharp = sharpModule.default;
      let processor = sharp(imageBuffer);

      // Apply region crop if specified
      if (args.region) {
        const { x, y, width, height } = args.region;

        if (width <= 0 || height <= 0) {
          return {
            success: false,
            error: 'region width and height must be positive',
            errorCode: 'INVALID_ARGS',
          };
        }
        if (x < 0 || y < 0) {
          return {
            success: false,
            error: 'region x and y must be non-negative',
            errorCode: 'INVALID_ARGS',
          };
        }

        processor = processor.extract({
          left: Math.round(x),
          top: Math.round(y),
          width: Math.round(width),
          height: Math.round(height),
        });
      }

      // Apply scaling if specified — resize based on current image dimensions
      if (typeof args.scale === 'number') {
        if (!Number.isFinite(args.scale) || args.scale <= 0) {
          return {
            success: false,
            error: 'scale must be a positive number',
            errorCode: 'INVALID_ARGS',
          };
        }

        if (args.scale !== 1) {
          const metadata = await processor.metadata();
          const currentWidth = metadata.width || 0;
          const currentHeight = metadata.height || 0;
          if (currentWidth > 0 && currentHeight > 0) {
            const width = Math.max(1, Math.round(currentWidth * args.scale));
            const height = Math.max(1, Math.round(currentHeight * args.scale));
            processor = processor.resize(width, height);
          }
        }
      }

      // Encode as JPEG if quality is specified, otherwise default to PNG
      let mimeType = 'image/png';
      if (typeof args.quality === 'number') {
        if (!Number.isFinite(args.quality) || args.quality < 1 || args.quality > 100) {
          return {
            success: false,
            error: 'quality must be in range 1..100',
            errorCode: 'INVALID_ARGS',
          };
        }
        mimeType = 'image/jpeg';
        imageBuffer = await processor.jpeg({ quality: Math.round(args.quality) }).toBuffer();
      } else {
        imageBuffer = await processor.png().toBuffer();
      }

      const response: Record<string, unknown> = {
        success: true,
        message: args.region ? 'Screenshot captured (cropped region)' : 'Screenshot captured',
        path: result.path,
        base64: imageBuffer.toString('base64'),
        mimeType,
        serial: args.serial,
        coordinateSystem: 'device-pixels',
        ...(typeof args.scale === 'number' ? { scale: args.scale } : {}),
        ...(typeof args.quality === 'number' ? { quality: Math.round(args.quality) } : {}),
      };

      // Query display density for coordinate-system documentation
      try {
        const [wmDensityResult, physicalDensityResult] = await Promise.all([
          adb.shell('wm density'),
          adb.shell('getprop ro.sf.lcd_density'),
        ]);
        if (wmDensityResult.success) {
          const match = wmDensityResult.output?.match(DENSITY_NUMBER_RE);
          if (match) response.density = parseInt(match[1], 10);
        }
        if (physicalDensityResult.success) {
          const match = physicalDensityResult.output?.match(DENSITY_NUMBER_RE);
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
        error: err.message || 'Screenshot failed',
      };
    }
  }
}
