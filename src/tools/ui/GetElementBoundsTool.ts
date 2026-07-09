/**
 * MCP Tool: ui_getElementBounds
 * Get bounding box and center coordinates of a UI element.
 */

import { getAdbClient } from '../../adb/adbClient.js';
import { type ElementMatch, resolveSelector, SelectorBuilder } from '../../ui/selectorEngine.js';
import { getUiAutomatorBridge } from '../../ui/uiAutomatorBridge.js';
import type { McpTool } from '../McpTool.js';

const DENSITY_NUMBER_RE = /(\d+)/;

export interface GetElementBoundsArgs {
  /** Unified selector: `@text:OK`, `@id:com.ex:id/btn`, `@class:android.widget.Button`, `@desc:Submit`, plain text, or XPath starting with `//`. */
  selector?: string;
  /** Android class name to match, e.g. `android.widget.Button`. */
  className?: string;
  /** Exact text match against the element's `text` attribute. */
  text?: string;
  /** Resource ID to match, e.g. `com.example:id/submit`. */
  resourceId?: string;
  /** Content description / accessibility label to match. */
  contentDesc?: string;
  /** Filter by app package name, e.g. `com.example.app`. */
  packageName?: string;
  /** Raw XPath expression (elements are `<node>` tags, e.g. `//node[@text="OK"]`). */
  xpath?: string;
  /** If true, also returns CSS-pixel coordinates (device-pixels ÷ density) for WebView/Playwright mapping. */
  includeCssPixels?: boolean;
  /** Optional device serial when multiple devices are connected. */
  serial?: string;
}

/**
 * Implements the `ui_getElementBounds` MCP tool.
 * Gets the bounding box and center coordinates of a UI element by resolving a selector
 * (unified, XPath, or named criteria) against the UIAutomator2 hierarchy.
 */
export class GetElementBoundsTool implements McpTool {
  readonly name = 'ui_getElementBounds';
  readonly description = `Get the bounding box and center coordinates of a UI element.

Finds the first element matching the given criteria and returns its screen coordinates.
Useful for:
- Getting exact touch coordinates before a tap
- Computing element size for scroll calculations
- Checking if elements overlap

Selector criteria are ANDed together. At least one is required.`;
  readonly inputSchema = {
    type: 'object' as const,
    properties: {
      selector: {
        type: 'string',
        description:
          'Unified selector: "@text:OK", "@id:com.ex:id/btn", "@class:android.widget.Button", "@desc:Submit", plain text (exact match), or XPath starting with //',
      },
      className: {
        type: 'string',
        description: 'Android class name, e.g. "android.widget.Button"',
      },
      text: {
        type: 'string',
        description: 'Exact text match',
      },
      resourceId: {
        type: 'string',
        description: 'Resource ID, e.g. "com.example:id/submit"',
      },
      contentDesc: {
        type: 'string',
        description: 'Content description / accessibility label',
      },
      packageName: {
        type: 'string',
        description: 'Package name filter, e.g. "com.example.app"',
      },
      xpath: {
        type: 'string',
        description: 'Raw XPath expression. Elements are <node> tags, e.g. //node[@text="OK"]',
      },
      includeCssPixels: {
        type: 'boolean',
        description:
          'If true, also returns CSS-pixel coordinates (device-pixels ÷ density). Useful for WebView or Playwright coordinate mapping.',
      },
      serial: {
        type: 'string',
        description: 'Optional device serial when multiple devices are connected',
      },
    },
    required: [],
  };

  /**
   * MCP entry point — delegates to {@link executeGetElementBounds}.
   * @param args - Raw arguments from the MCP client (validated against inputSchema).
   * @returns Tool result object with `success` boolean and bounds data/error.
   */
  async execute(args: Record<string, unknown>): Promise<object> {
    return this.executeGetElementBounds(args as unknown as GetElementBoundsArgs);
  }

  /**
   * Performs the element bounds retrieval on the device.
   * Resolves the selector (unified, XPath, or SelectorBuilder from named criteria),
   * queries UIAutomator2, and computes the bounding box and center of the first match.
   * Optionally computes CSS-pixel coordinates by dividing by the device density factor.
   * @param args - Typed get-element-bounds arguments.
   * @returns Bounds with left/top/right/bottom, width/height, center, and optionally CSS pixels, or error.
   */
  async executeGetElementBounds(args: GetElementBoundsArgs): Promise<object> {
    const bridge = getUiAutomatorBridge();
    const adb = getAdbClient(args.serial);

    const hasAnySelector =
      args.selector ||
      args.xpath ||
      args.className ||
      args.text ||
      args.resourceId ||
      args.contentDesc ||
      args.packageName;

    if (!hasAnySelector) {
      return {
        success: false,
        error: 'At least one selector criterion is required',
        errorCode: 'MISSING_SELECTOR',
        suggestion: 'Provide className, text, resourceId, contentDesc, packageName, or xpath',
      };
    }

    try {
      bridge.clearCache();

      let elements: ElementMatch[];
      if (args.selector) {
        const resolved = resolveSelector(args.selector);
        elements = await bridge.findByXPath(resolved.xpath);
      } else if (args.xpath) {
        elements = await bridge.findByXPath(args.xpath);
      } else {
        const builder = new SelectorBuilder();
        if (args.className) builder.byClass(args.className);
        if (args.text) builder.byText(args.text);
        if (args.resourceId) builder.byResourceId(args.resourceId);
        if (args.contentDesc) builder.byContentDesc(args.contentDesc);
        if (args.packageName) builder.byPackage(args.packageName);
        elements = await bridge.findByXPath(builder.build());
      }

      if (elements.length === 0) {
        return {
          success: false,
          error: 'No matching element found',
          errorCode: 'ELEMENT_NOT_FOUND',
          suggestion: 'Use ui_findElements to explore available elements on screen',
        };
      }

      const el = elements[0].node;
      const { left, top, right, bottom } = el.bounds;
      const width = right - left;
      const height = bottom - top;
      const centerX = Math.round(left + width / 2);
      const centerY = Math.round(top + height / 2);

      const result: Record<string, unknown> = {
        success: true,
        element: {
          className: el.className,
          text: el.text,
          resourceId: el.resourceId,
          contentDesc: el.contentDesc,
          packageName: el.packageName,
          clickable: el.clickable,
          enabled: el.enabled,
        },
        bounds: { left, top, right, bottom, width, height },
        center: { x: centerX, y: centerY },
        matchCount: elements.length,
      };

      if (args.includeCssPixels) {
        try {
          const densityResult = await adb.shell('wm density');
          const match = densityResult.success && densityResult.output?.match(DENSITY_NUMBER_RE);
          if (match) {
            const density = parseInt(match[1], 10) / 160; // CSS px = dp, 160dpi baseline
            result.cssPixels = {
              centerX: Math.round(centerX / density),
              centerY: Math.round(centerY / density),
              bounds: {
                left: Math.round(left / density),
                top: Math.round(top / density),
                right: Math.round(right / density),
                bottom: Math.round(bottom / density),
                width: Math.round(width / density),
                height: Math.round(height / density),
              },
              density,
            };
          }
        } catch {
          // Non-critical: omit cssPixels if density unavailable
        }
      }

      return result;
    } catch (error) {
      return {
        success: false,
        // biome-ignore lint/nursery/noBaseToString: String() on unknown error is intentional
        error: error instanceof Error ? error.message : String(error),
        errorCode: 'BRIDGE_ERROR',
      };
    }
  }
}
