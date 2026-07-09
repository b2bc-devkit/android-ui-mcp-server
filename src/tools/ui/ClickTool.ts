/**
 * MCP Tool: click
 * Click on an element by XPath selector
 */

import { getAdbClient } from '../../adb/adbClient.js';
import { isValidXPath } from '../../ui/selectorEngine.js';
import { getUiAutomatorBridge } from '../../ui/uiAutomatorBridge.js';
import type { McpTool } from '../McpTool.js';

export interface ClickArgs {
  /** XPath selector to identify the element to click (e.g. `//node[@text='OK']`). */
  selector?: string;
  /** X coordinate for direct tap (alternative to selector). */
  x?: number;
  /** Y coordinate for direct tap (alternative to selector). */
  y?: number;
  /** Optional device serial when multiple devices are connected. */
  serial?: string;
}

/**
 * Implements the `ui_click` MCP tool.
 * Clicks on a UI element either by XPath selector or at specific coordinates.
 */
export class ClickTool implements McpTool {
  readonly name = 'ui_click';
  readonly description =
    `Click on a UI element on the Android device. Use XPath selector to identify the element.

Common XPath patterns:
- By text: //node[@text='Button Text']
- By resource ID: //node[@resource-id='com.example:id/button']
- By class: //node[@class='android.widget.Button']
- By content description: //node[@content-desc='Menu']
- Combined: //node[@class='android.widget.Button' and @text='OK']
- Contains text: //node[contains(@text, 'Hello')]`;
  readonly inputSchema = {
    type: 'object' as const,
    properties: {
      selector: {
        type: 'string',
        description: 'XPath selector to find the element to click',
      },
      x: {
        type: 'number',
        description: 'X coordinate for direct tap (optional, use instead of selector)',
      },
      y: {
        type: 'number',
        description: 'Y coordinate for direct tap (optional, use instead of selector)',
      },
      serial: {
        type: 'string',
        description: 'Optional device serial to target when multiple Android devices are connected',
      },
    },
    required: [],
  };

  /**
   * MCP entry point — delegates to {@link executeClick}.
   * @param args - Raw arguments from the MCP client (validated against inputSchema).
   * @returns Tool result object with `success` boolean and data/error.
   */
  async execute(args: Record<string, unknown>): Promise<object> {
    return this.executeClick(args as unknown as ClickArgs);
  }

  /**
   * Performs the click operation on the device.
   * Validates coordinates against screen bounds, resolves XPath selectors via UIAutomator2.
   * @param args - Typed click arguments.
   * @returns Click result with coordinates and element info, or error.
   */
  async executeClick(args: ClickArgs): Promise<object> {
    const bridge = getUiAutomatorBridge();
    const adb = getAdbClient(args.serial);

    try {
      // Direct coordinates tap
      if (args.x !== undefined && args.y !== undefined) {
        // BUG-24: Validate coordinates against logical screen bounds
        const screenSize = await adb.getLogicalScreenSize();
        if (screenSize) {
          if (args.x < 0 || args.x > screenSize.width || args.y < 0 || args.y > screenSize.height) {
            return {
              success: false,
              error: `Coordinates (${args.x}, ${args.y}) are out of screen bounds. Screen size: ${screenSize.width}x${screenSize.height}`,
              errorCode: 'OUT_OF_BOUNDS',
            };
          }
        }

        const result = await bridge.clickAt(args.x, args.y);

        if (!result.success) {
          return {
            success: false,
            error: result.error,
          };
        }

        return {
          success: true,
          message: `Tapped at coordinates (${args.x}, ${args.y})`,
          x: args.x,
          y: args.y,
        };
      }

      // Selector-based click
      if (!args.selector) {
        return {
          success: false,
          error: 'Either selector or x/y coordinates must be provided',
        };
      }

      if (!isValidXPath(args.selector)) {
        return {
          success: false,
          error: `Invalid XPath selector: ${args.selector}`,
          hint: 'Use XPath syntax like: //node[@text="Button"]',
        };
      }

      const result = await bridge.click(args.selector);

      if (!result.success) {
        return {
          success: false,
          error: result.error,
          selector: args.selector,
        };
      }

      return {
        success: true,
        message: `Clicked on element at (${result.x}, ${result.y})`,
        x: result.x,
        y: result.y,
        element: result.element
          ? {
              text: result.element.text,
              resourceId: result.element.resourceId,
              className: result.element.className,
              contentDesc: result.element.contentDesc,
            }
          : undefined,
      };
    } catch (error: unknown) {
      const err = error as { message?: string };
      return {
        success: false,
        error: err.message || 'Click failed',
      };
    }
  }
}
