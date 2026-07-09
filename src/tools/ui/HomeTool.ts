/**
 * MCP Tool: ui_home
 * Press the Android Home button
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

export interface HomeArgs {
  /** Optional device serial when multiple devices are connected. */
  serial?: string;
}

/**
 * Implements the `ui_home` MCP tool.
 * Presses the Android Home button via ADB keyevent.
 */
export class HomeTool implements McpTool {
  readonly name = 'ui_home';
  readonly description = 'Press the Android Home button';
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
   * MCP entry point — delegates to {@link executeHome}.
   * @param args - Raw arguments from the MCP client (validated against inputSchema).
   * @returns Tool result object with `success` boolean and message/error.
   */
  async execute(args: Record<string, unknown>): Promise<object> {
    return this.executeHome(args as unknown as HomeArgs);
  }

  /**
   * Performs the Home button press on the device.
   * Sends Android keycode 3 (KEYCODE_HOME) via ADB.
   * @param args - Typed home arguments.
   * @returns Home result with confirmation message, or error.
   */
  async executeHome(args: HomeArgs): Promise<object> {
    const adb = getAdbClient(args.serial);

    try {
      const result = await adb.keyEvent(KEYCODES.home);

      if (!result.success) {
        return {
          success: false,
          error: result.error || 'Failed to press home button',
        };
      }

      return {
        success: true,
        message: 'Home button pressed',
      };
    } catch (error: unknown) {
      const err = error as { message?: string };
      return {
        success: false,
        error: err.message || 'Failed to press home button',
      };
    }
  }
}
