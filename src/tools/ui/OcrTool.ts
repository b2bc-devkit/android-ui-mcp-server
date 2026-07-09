/**
 * MCP Tool: ui_ocr
 * Perform OCR (Optical Character Recognition) on the screen
 */

// biome-ignore lint/performance/noNamespaceImport: Node.js built-in module
import * as fs from 'node:fs';
// biome-ignore lint/performance/noNamespaceImport: Node.js built-in module
import * as os from 'node:os';
// biome-ignore lint/performance/noNamespaceImport: Node.js built-in module
import * as path from 'node:path';
import { getAdbClient } from '../../adb/adbClient.js';
import type { McpTool } from '../McpTool.js';

export interface OcrArgs {
  /** Optional device serial when multiple devices are connected. */
  serial?: string;
  /** Screen region to OCR (optional — defaults to full screen). */
  region?: {
    /** Left edge of the region in pixels. */
    left: number;
    /** Top edge of the region in pixels. */
    top: number;
    /** Right edge of the region in pixels. */
    right: number;
    /** Bottom edge of the region in pixels. */
    bottom: number;
  };
  /** OCR language code (default: eng). Examples: eng, pol, deu, fra, spa. */
  language?: string;
  /** Include word-level bounding boxes in result (default: false). */
  returnWords?: boolean;
}

/** Represents a single recognized word with its text, confidence, and bounding box. */
interface OcrWord {
  text: string;
  confidence: number;
  bbox: {
    x: number;
    y: number;
    width: number;
    height: number;
  };
}

/**
 * Implements the `ui_ocr` MCP tool.
 * Performs OCR (Optical Character Recognition) on the device screen or a specific region using Tesseract.js.
 */
export class OcrTool implements McpTool {
  readonly name = 'ui_ocr';
  readonly description = `Perform OCR (Optical Character Recognition) on the device screen.

Extracts text from the screen or a specific region.
Returns text content along with word bounding boxes.

Useful for:
- Reading text from games
- Applications without accessibility info
- Canvas/WebGL content
- Verifying visual text content`;
  readonly inputSchema = {
    type: 'object' as const,
    properties: {
      region: {
        type: 'object',
        description: 'Screen region to OCR (optional - defaults to full screen)',
        properties: {
          left: { type: 'number' },
          top: { type: 'number' },
          right: { type: 'number' },
          bottom: { type: 'number' },
        },
      },
      language: {
        type: 'string',
        description: 'OCR language code (default: eng). Examples: eng, pol, deu, fra, spa',
      },
      returnWords: {
        type: 'boolean',
        description: 'Include word-level bounding boxes in result (default: false)',
      },
      serial: {
        type: 'string',
        description: 'Optional device serial to target when multiple Android devices are connected',
      },
    },
    required: [],
  };

  /**
   * MCP entry point — delegates to {@link executeOcr}.
   * @param args - Raw arguments from the MCP client (validated against inputSchema).
   * @returns Tool result object with `success` boolean and data/error.
   */
  async execute(args: Record<string, unknown>): Promise<object> {
    return this.executeOcr(args as unknown as OcrArgs);
  }

  /**
   * Performs OCR on the device screen or a specified region.
   * Takes a screenshot, optionally crops it, then runs Tesseract.js recognition.
   * @param args - Typed OCR arguments.
   * @returns OCR result with text, confidence, and optional word/line bounding boxes.
   */
  async executeOcr(args: OcrArgs): Promise<object> {
    const adb = getAdbClient(args.serial);
    const language = args.language || 'eng';

    try {
      // Take screenshot
      const screenshotPath = path.join(os.tmpdir(), `screenshot_${Date.now()}.png`);
      const result = await adb.screenshot(screenshotPath);

      if (!result.success || !result.path) {
        return {
          success: false,
          error: result.error || 'Failed to take screenshot',
        };
      }

      let imagePath = screenshotPath;

      // If region specified, crop the image
      if (args.region) {
        const sharp = (await import('sharp')).default;
        const croppedPath = path.join(os.tmpdir(), `cropped_${Date.now()}.png`);

        await sharp(screenshotPath)
          .extract({
            left: Math.round(args.region.left),
            top: Math.round(args.region.top),
            width: Math.round(args.region.right - args.region.left),
            height: Math.round(args.region.bottom - args.region.top),
          })
          .toFile(croppedPath);

        imagePath = croppedPath;
      }

      // Perform OCR
      const TesseractModule = await import('tesseract.js');
      const Tesseract = TesseractModule.default;
      const { data } = await Tesseract.recognize(imagePath, language, {
        logger: () => {}, // Suppress progress logs
      });

      // Clean up temp files
      try {
        fs.unlinkSync(screenshotPath);
        if (imagePath !== screenshotPath) {
          fs.unlinkSync(imagePath);
        }
      } catch {
        // Ignore cleanup errors
      }

      // Calculate offset for region-based OCR
      const offsetX = args.region?.left || 0;
      const offsetY = args.region?.top || 0;

      const response: Record<string, unknown> = {
        success: true,
        text: data.text.trim(),
        confidence: Math.round(data.confidence),
        language,
        serial: args.serial,
      };

      if (args.returnWords) {
        const words: OcrWord[] = (data.words ?? []).map(
          (word: {
            text: string;
            confidence: number;
            bbox: { x0: number; y0: number; x1: number; y1: number };
          }) => ({
            text: word.text,
            confidence: Math.round(word.confidence),
            bbox: {
              x: word.bbox.x0 + offsetX,
              y: word.bbox.y0 + offsetY,
              width: word.bbox.x1 - word.bbox.x0,
              height: word.bbox.y1 - word.bbox.y0,
            },
          }),
        );

        response.words = words;
        response.wordCount = words.length;
      }

      // Also return lines for easier processing
      // BUG-25: Fall back to synthesizing lines from data.text when data.lines is empty
      const rawLines = (data.lines ?? []).filter((line: { text: string }) => line.text.trim());
      if (rawLines.length === 0 && data.text?.trim()) {
        response.lines = data.text
          .trim()
          .split('\n')
          .filter((t: string) => t.trim())
          .map((t: string) => ({ text: t.trim(), confidence: Math.round(data.confidence) }));
      } else {
        response.lines = rawLines.map(
          (line: {
            text: string;
            confidence: number;
            bbox: { x0: number; y0: number; x1: number; y1: number };
          }) => ({
            text: line.text.trim(),
            confidence: Math.round(line.confidence),
            bbox: {
              x: line.bbox.x0 + offsetX,
              y: line.bbox.y0 + offsetY,
              width: line.bbox.x1 - line.bbox.x0,
              height: line.bbox.y1 - line.bbox.y0,
            },
          }),
        );
      }

      return response;
    } catch (error: unknown) {
      const err = error as { message?: string };
      return {
        success: false,
        error: err.message || 'OCR failed',
      };
    }
  }
}
