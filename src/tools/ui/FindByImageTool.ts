/**
 * MCP Tool: ui_findByImage
 * Find UI elements by template image matching
 */

// biome-ignore lint/performance/noNamespaceImport: Node.js built-in module
import * as fs from 'node:fs';
// biome-ignore lint/performance/noNamespaceImport: Node.js built-in module
import * as os from 'node:os';
// biome-ignore lint/performance/noNamespaceImport: Node.js built-in module
import * as path from 'node:path';
import { getAdbClient } from '../../adb/adbClient.js';
import type { McpTool } from '../McpTool.js';

interface JimpImage {
  bitmap: { width: number; height: number };
  getPixelColor(x: number, y: number): number;
}

/**
 * Reads an image from a file path or Buffer and returns a lightweight wrapper
 * with pixel access via `getPixelColor`.
 * @param input - File path or Buffer containing the image (PNG, JPEG, etc.).
 * @returns A JimpImage-compatible object with width, height, and per-pixel RGBA access.
 */
async function readImage(input: string | Buffer): Promise<JimpImage> {
  const sharpModule = await import('sharp');
  const sharp = sharpModule.default;
  const img = sharp(input);
  const meta = await img.metadata();
  const width = meta.width ?? 0;
  const height = meta.height ?? 0;
  const { data } = await sharp(input).ensureAlpha().raw().toBuffer({ resolveWithObject: true });
  return {
    bitmap: { width, height },
    getPixelColor(x: number, y: number): number {
      const idx = (y * width + x) * 4;
      const r = data[idx] ?? 0;
      const g = data[idx + 1] ?? 0;
      const b = data[idx + 2] ?? 0;
      const a = data[idx + 3] ?? 0;
      return ((r << 24) | (g << 16) | (b << 8) | a) >>> 0;
    },
  };
}

export interface FindByImageArgs {
  /** Path to the template image file on the host machine. */
  templatePath?: string;
  /** Base64-encoded template image (alternative to templatePath). */
  templateBase64?: string;
  /** Match confidence threshold from 0 to 1 (default: 0.8). Higher values require stricter pixel matching. */
  threshold?: number;
  /** If true, return all matches above threshold instead of just the best one. */
  returnAllMatches?: boolean;
  /** Optional device serial when multiple devices are connected. */
  serial?: string;
}

interface MatchResult {
  x: number;
  y: number;
  width: number;
  height: number;
  centerX: number;
  centerY: number;
  confidence: number;
}

/**
 * Simple template matching using pixel comparison.
 * Scans the screen image at a step interval, comparing template pixels against the
 * corresponding screen region, and returns locations where the match confidence
 * exceeds the given threshold.
 * @param screenImage - The full screenshot to search within.
 * @param templateImage - The template image to locate.
 * @param threshold - Minimum confidence (0–1) for a match to be returned.
 * @returns Array of match results sorted by confidence (highest first).
 */
async function findTemplateInImage(
  screenImage: JimpImage,
  templateImage: JimpImage,
  threshold: number,
): Promise<MatchResult[]> {
  const screenWidth = screenImage.bitmap.width;
  const screenHeight = screenImage.bitmap.height;
  const templateWidth = templateImage.bitmap.width;
  const templateHeight = templateImage.bitmap.height;

  const matches: MatchResult[] = [];
  const step = 4; // Check every 4 pixels for performance

  // Scan through possible positions
  for (let y = 0; y <= screenHeight - templateHeight; y += step) {
    for (let x = 0; x <= screenWidth - templateWidth; x += step) {
      let matchingPixels = 0;
      let totalPixels = 0;

      // Compare pixels
      for (let ty = 0; ty < templateHeight; ty += 2) {
        for (let tx = 0; tx < templateWidth; tx += 2) {
          const screenPixel = screenImage.getPixelColor(x + tx, y + ty);
          const templatePixel = templateImage.getPixelColor(tx, ty);

          // Extract RGB components
          const sr = (screenPixel >> 24) & 0xff;
          const sg = (screenPixel >> 16) & 0xff;
          const sb = (screenPixel >> 8) & 0xff;

          const tr = (templatePixel >> 24) & 0xff;
          const tg = (templatePixel >> 16) & 0xff;
          const tb = (templatePixel >> 8) & 0xff;

          // Calculate color distance
          const colorDiff = Math.abs(sr - tr) + Math.abs(sg - tg) + Math.abs(sb - tb);

          if (colorDiff < 50) {
            // Allow some color variance
            matchingPixels++;
          }
          totalPixels++;
        }
      }

      const confidence = matchingPixels / totalPixels;

      if (confidence >= threshold) {
        matches.push({
          x,
          y,
          width: templateWidth,
          height: templateHeight,
          centerX: x + templateWidth / 2,
          centerY: y + templateHeight / 2,
          confidence,
        });

        // Skip nearby area to avoid overlapping matches
        x += templateWidth / 2;
      }
    }
  }

  // Sort by confidence
  matches.sort((a, b) => b.confidence - a.confidence);

  return matches;
}

/**
 * Implements the `ui_findByImage` MCP tool.
 * Finds a UI element by matching a template image against a screenshot of the current screen.
 * Supports file path or base64-encoded templates and returns match coordinates with confidence scores.
 */
export class FindByImageTool implements McpTool {
  readonly name = 'ui_findByImage';
  readonly description = `Find a UI element by matching a template image on the screen.

Uses template matching to locate an image on the current screen.
Supports both file path and base64 encoded template images.

Useful for:
- Games and custom UI that don't have accessibility info
- Canvas-based applications
- WebView content without DOM access
- Visual verification testing`;
  readonly inputSchema = {
    type: 'object' as const,
    properties: {
      templatePath: {
        type: 'string',
        description: 'Path to template image file',
      },
      templateBase64: {
        type: 'string',
        description: 'Base64 encoded template image (alternative to templatePath)',
      },
      threshold: {
        type: 'number',
        description: 'Match threshold (0-1, default: 0.8). Higher = stricter matching',
      },
      returnAllMatches: {
        type: 'boolean',
        description: 'Return all matches above threshold (default: false, returns best match only)',
      },
      serial: {
        type: 'string',
        description: 'Optional device serial to target when multiple Android devices are connected',
      },
    },
    required: [],
  };

  /**
   * MCP entry point — delegates to {@link executeFindByImage}.
   * @param args - Raw arguments from the MCP client (validated against inputSchema).
   * @returns Tool result object with `success` boolean and match data/error.
   */
  async execute(args: Record<string, unknown>): Promise<object> {
    return this.executeFindByImage(args as unknown as FindByImageArgs);
  }

  /**
   * Performs the image-based element search on the device.
   * Loads the template from a file or base64 string, takes a screenshot, runs template
   * matching, and scales match coordinates from physical to logical screen resolution.
   * @param args - Typed find-by-image arguments.
   * @returns Best match (or all matches) with coordinates and confidence, or error.
   */
  async executeFindByImage(args: FindByImageArgs): Promise<object> {
    const adb = getAdbClient(args.serial);
    const threshold = args.threshold || 0.8;

    try {
      // Load template image
      let templateImage: JimpImage;

      if (args.templatePath) {
        if (!fs.existsSync(args.templatePath)) {
          return {
            success: false,
            error: `Template file not found: ${args.templatePath}`,
          };
        }
        templateImage = await readImage(args.templatePath);
      } else if (args.templateBase64) {
        const buffer = Buffer.from(args.templateBase64, 'base64');
        templateImage = await readImage(buffer);
      } else {
        return {
          success: false,
          error: 'Either templatePath or templateBase64 must be provided',
        };
      }

      // Take screenshot
      const screenshotPath = path.join(os.tmpdir(), `screenshot_${Date.now()}.png`);
      let screenshotCreated = false;
      try {
        const result = await adb.screenshot(screenshotPath);

        if (!result.success || !result.path) {
          return {
            success: false,
            error: result.error || 'Failed to take screenshot',
          };
        }
        screenshotCreated = true;

        // Load screenshot
        const screenImage = await readImage(screenshotPath);

        // Get logical screen size for coordinate scaling.
        // Screenshots are taken at physical resolution, but touch events use logical (override) coords.
        const logicalSize = await adb.getLogicalScreenSize();
        const physW = screenImage.bitmap.width;
        const physH = screenImage.bitmap.height;
        const scaleX = logicalSize ? logicalSize.width / physW : 1;
        const scaleY = logicalSize ? logicalSize.height / physH : 1;

        // Find matches
        const matches = await findTemplateInImage(screenImage, templateImage, threshold);

        if (matches.length === 0) {
          return {
            success: false,
            error: 'Template not found on screen',
            threshold,
          };
        }

        if (args.returnAllMatches) {
          return {
            success: true,
            matches: matches.map((m) => ({
              x: Math.round(m.x * scaleX),
              y: Math.round(m.y * scaleY),
              width: Math.round(m.width * scaleX),
              height: Math.round(m.height * scaleY),
              centerX: Math.round(m.centerX * scaleX),
              centerY: Math.round(m.centerY * scaleY),
              confidence: Math.round(m.confidence * 100) / 100,
            })),
            count: matches.length,
          };
        }

        // Return best match
        const best = matches[0];
        return {
          success: true,
          x: Math.round(best.x * scaleX),
          y: Math.round(best.y * scaleY),
          width: Math.round(best.width * scaleX),
          height: Math.round(best.height * scaleY),
          centerX: Math.round(best.centerX * scaleX),
          centerY: Math.round(best.centerY * scaleY),
          confidence: Math.round(best.confidence * 100) / 100,
          serial: args.serial,
        };
      } finally {
        if (screenshotCreated) {
          try {
            fs.unlinkSync(screenshotPath);
          } catch {
            // Ignore cleanup errors
          }
        }
      }
    } catch (error: unknown) {
      const err = error as { message?: string };
      return {
        success: false,
        error: err.message || 'Image matching failed',
      };
    }
  }
}
