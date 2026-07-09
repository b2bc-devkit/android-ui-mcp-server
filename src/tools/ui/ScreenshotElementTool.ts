/**
 * MCP Tool: ui_screenshotElement
 * Take a screenshot of a specific UI element
 */

// biome-ignore lint/performance/noNamespaceImport: Node.js built-in module
import * as fs from 'node:fs';
// biome-ignore lint/performance/noNamespaceImport: Node.js built-in module
import * as os from 'node:os';
// biome-ignore lint/performance/noNamespaceImport: Node.js built-in module
import * as path from 'node:path';
import { getAdbClient } from '../../adb/adbClient.js';
import { resolveSelector } from '../../ui/selectorEngine.js';
import { getUiAutomatorBridge } from '../../ui/uiAutomatorBridge.js';
import type { McpTool } from '../McpTool.js';

export interface ScreenshotElementArgs {
  /** Selector to find the element. Supports XPath (//...), @id:, @desc:, @class:, @text:, or plain text. */
  selector: string;
  /** Padding around the element in pixels (default: 0). */
  padding?: number;
  /** Optional device serial when multiple devices are connected. */
  serial?: string;
}

/**
 * Implements the `ui_screenshotElement` MCP tool.
 * Takes a screenshot of a specific UI element identified by a selector, cropping it from a full screenshot.
 */
export class ScreenshotElementTool implements McpTool {
  readonly name = 'ui_screenshotElement';
  readonly description = `Take a screenshot of a specific UI element identified by a selector.
Returns the cropped image as base64 PNG.

Selector formats:
  //xpath/expression       - XPath (any expression starting with // or (/)
  @id:resource.id/name     - resource-id match
  @desc:content description - content-desc match
  @class:android.widget.X  - class/className match
  @text:exact text         - explicit text match
  plain text               - shorthand for @text: (exact text match)

Useful for:
- AI visual analysis of specific elements
- UI comparison and regression testing
- Capturing element state for documentation`;
  readonly inputSchema = {
    type: 'object' as const,
    properties: {
      selector: {
        type: 'string',
        description:
          'Selector to find the element. Supports XPath (//...), @id:, @desc:, @class:, @text:, or plain text.',
      },
      padding: {
        type: 'number',
        description: 'Padding around the element in pixels (default: 0)',
      },
      serial: {
        type: 'string',
        description: 'Optional device serial to target when multiple Android devices are connected',
      },
    },
    required: ['selector'],
  };

  /**
   * MCP entry point — delegates to {@link executeScreenshotElement}.
   * @param args - Raw arguments from the MCP client (validated against inputSchema).
   * @returns Tool result object with `success` boolean and data/error.
   */
  async execute(args: Record<string, unknown>): Promise<object> {
    return this.executeScreenshotElement(args as unknown as ScreenshotElementArgs);
  }

  /**
   * Takes a screenshot of a specific UI element by locating it, capturing a full screenshot, and cropping.
   * @param args - Typed screenshot-element arguments.
   * @returns Cropped element screenshot as base64 PNG or error.
   */
  async executeScreenshotElement(args: ScreenshotElementArgs): Promise<object> {
    if (!args.selector || typeof args.selector !== 'string') {
      return {
        success: false,
        error: 'selector must be a non-empty string',
        hint: 'Selector examples: "//node[@text=\'Login\']" , "@id:com.example:id/button", "@desc:Submit", "Login"',
        errorCode: 'INVALID_SELECTOR_TYPE',
      };
    }

    const bridge = getUiAutomatorBridge();
    const adb = getAdbClient(args.serial);
    const padding = args.padding || 0;

    try {
      const resolved = resolveSelector(args.selector);

      // Find the element
      const elements = await bridge.findByXPath(resolved.xpath);

      if (elements.length === 0) {
        return {
          success: false,
          error: `No element found matching: ${args.selector}`,
          selectorType: resolved.type,
          resolvedXPath: resolved.xpath,
        };
      }

      const element = elements[0];
      const bounds = element.node.bounds;

      if (!bounds) {
        return {
          success: false,
          error: 'Element has no bounds',
        };
      }

      // Take full screenshot
      const screenshotPath = path.join(os.tmpdir(), `screenshot_${Date.now()}.png`);
      const result = await adb.screenshot(screenshotPath);

      if (!result.success || !result.path) {
        return {
          success: false,
          error: result.error || 'Failed to take screenshot',
        };
      }

      // Calculate crop region with padding
      const left = Math.max(0, bounds.left - padding);
      const top = Math.max(0, bounds.top - padding);
      const width = bounds.right - bounds.left + padding * 2;
      const height = bounds.bottom - bounds.top + padding * 2;

      // Crop the image using sharp
      const sharpModule = await import('sharp');
      const sharp = sharpModule.default;
      const croppedBuffer = await sharp(screenshotPath)
        .extract({
          left: Math.round(left),
          top: Math.round(top),
          width: Math.round(width),
          height: Math.round(height),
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
          height,
        },
        element: {
          text: element.node.text,
          resourceId: element.node.resourceId,
          className: element.node.className,
          contentDesc: element.node.contentDesc,
        },
      };
    } catch (error: unknown) {
      const err = error as { message?: string };
      return {
        success: false,
        error: err.message || 'Failed to capture element screenshot',
      };
    }
  }
}
