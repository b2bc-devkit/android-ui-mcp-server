/**
 * MCP Tool: ui_back
 * Press the Android Back button
 */

import { getAdbClient } from '../../adb/adbClient.js';
import type { McpTool } from '../McpTool.js';

// Key codes for system buttons
const KEYCODES = {
  back: 4,
  home: 3,
  recentApps: 187,
  menu: 82,
  power: 26,
  volumeUp: 24,
  volumeDown: 25,
  mute: 164,
  camera: 27,
  enter: 66,
  delete: 67,
  tab: 61,
};

export interface BackArgs {
  /** Optional device serial when multiple devices are connected. */
  serial?: string;
}

/**
 * Implements the `ui_back` MCP tool.
 * Presses the Android Back button via ADB keyevent.
 */
export class BackTool implements McpTool {
  readonly name = 'ui_back';
  readonly description = 'Press the Android Back button';
  readonly inputSchema = {
    type: 'object' as const,
    properties: {
      serial: {
        type: 'string',
        description: 'Optional device serial to target when multiple Android devices are connected',
      },
    },
    required: [],
  };

  /**
   * MCP entry point — delegates to {@link executeBack}.
   * @param args - Raw arguments from the MCP client (validated against inputSchema).
   * @returns Tool result object with `success` boolean and message/error.
   */
  async execute(args: Record<string, unknown>): Promise<object> {
    return this.executeBack(args as unknown as BackArgs);
  }

  /**
   * Performs the Back button press on the device.
   * Sends Android keycode 4 (KEYCODE_BACK) via ADB.
   * @param args - Typed back arguments.
   * @returns Back result with confirmation message, or error.
   */
  async executeBack(args: BackArgs): Promise<object> {
    const adb = getAdbClient(args.serial);

    try {
      const result = await adb.keyEvent(KEYCODES.back);

      if (!result.success) {
        return {
          success: false,
          error: result.error || 'Failed to press back button',
        };
      }

      return {
        success: true,
        message: 'Back button pressed',
      };
    } catch (error: unknown) {
      const err = error as { message?: string };
      return {
        success: false,
        error: err.message || 'Failed to press back button',
      };
    }
  }
}
