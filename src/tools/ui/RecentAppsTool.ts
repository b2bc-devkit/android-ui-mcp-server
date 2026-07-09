/**
 * MCP Tool: ui_recentApps
 * Open the Recent Apps (App Switcher) view
 */

import { getAdbClient } from '../../adb/adbClient.js';
import type { McpTool } from '../McpTool.js';

// Key codes for system buttons
const KEYCODES = {
  /** KEYCODE_BACK (4) — navigates back. */
  back: 4,
  /** KEYCODE_HOME (3) — goes to the home screen. */
  home: 3,
  /** KEYCODE_APP_SWITCH (187) — opens the recent apps / app switcher view. */
  recentApps: 187,
  /** KEYCODE_MENU (82) — opens the menu. */
  menu: 82,
  /** KEYCODE_POWER (26) — power button. */
  power: 26,
  /** KEYCODE_VOLUME_UP (24) — increases volume. */
  volumeUp: 24,
  /** KEYCODE_VOLUME_DOWN (25) — decreases volume. */
  volumeDown: 25,
  /** KEYCODE_VOLUME_MUTE (164) — mutes volume. */
  mute: 164,
  /** KEYCODE_CAMERA (27) — camera button. */
  camera: 27,
  /** KEYCODE_ENTER (66) — enter key. */
  enter: 66,
  /** KEYCODE_DEL (67) — delete/backspace key. */
  delete: 67,
  /** KEYCODE_TAB (61) — tab key. */
  tab: 61,
};

export interface RecentAppsArgs {
  /** Optional device serial when multiple devices are connected. */
  serial?: string;
}

/**
 * Implements the `ui_recentApps` MCP tool.
 * Opens the Recent Apps (App Switcher) view by sending the APP_SWITCH key event.
 */
export class RecentAppsTool implements McpTool {
  readonly name = 'ui_recentApps';
  readonly description = 'Open the Recent Apps (App Switcher) view';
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
   * MCP entry point — delegates to {@link executeRecentApps}.
   * @param args - Raw arguments from the MCP client (validated against inputSchema).
   * @returns Tool result object with `success` boolean and data/error.
   */
  async execute(args: Record<string, unknown>): Promise<object> {
    return this.executeRecentApps(args as unknown as RecentAppsArgs);
  }

  /**
   * Opens the Recent Apps view by sending the APP_SWITCH key event.
   * @param args - Typed recent-apps arguments.
   * @returns Result of the key event or error.
   */
  async executeRecentApps(args: RecentAppsArgs): Promise<object> {
    const adb = getAdbClient(args.serial);

    try {
      const result = await adb.keyEvent(KEYCODES.recentApps);

      if (!result.success) {
        return {
          success: false,
          error: result.error || 'Failed to open recent apps',
        };
      }

      return {
        success: true,
        message: 'Recent apps opened',
      };
    } catch (error: unknown) {
      const err = error as { message?: string };
      return {
        success: false,
        error: err.message || 'Failed to open recent apps',
      };
    }
  }
}
