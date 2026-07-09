/**
 * MCP Tool: ui_getCurrentActivity
 * Get the name of the current foreground activity
 */

import { getAdbClient } from '../../adb/adbClient.js';
import type { McpTool } from '../McpTool.js';

const WINDOW_FOCUS_RE = /Window\{[^}]+ ([^\s}]+)\}/;
const ACTIVITY_RECORD_RE = /ActivityRecord\{[^}]+ u\d+ ([^\s}]+)/;

export interface GetCurrentActivityArgs {
  /** Optional device serial when multiple devices are connected. */
  serial?: string;
}

/**
 * Implements the `ui_getCurrentActivity` MCP tool.
 * Gets the name of the current foreground activity using `dumpsys` commands.
 */
export class GetCurrentActivityTool implements McpTool {
  readonly name = 'ui_getCurrentActivity';
  readonly description = `Get the current foreground activity name.

Returns:
- Package name
- Activity name
- Full component name

Useful for:
- Understanding which screen the app is on
- Navigation verification
- Detecting errors or unexpected screens`;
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
   * MCP entry point — delegates to {@link executeGetCurrentActivity}.
   * @param args - Raw arguments from the MCP client (validated against inputSchema).
   * @returns Tool result object with `success` boolean and activity info/error.
   */
  async execute(args: Record<string, unknown>): Promise<object> {
    return this.executeGetCurrentActivity(args as unknown as GetCurrentActivityArgs);
  }

  /**
   * Performs the current-activity lookup on the device.
   * First tries `dumpsys activity activities` (mResumedActivity), then falls back to
   * `dumpsys window` (mCurrentFocus) if the primary method fails.
   * Parses the component name into package and activity, expanding shorthand notation.
   * @param args - Typed get-current-activity arguments.
   * @returns Activity info with package name, activity name, and component name, or error.
   */
  async executeGetCurrentActivity(args: GetCurrentActivityArgs): Promise<object> {
    const adb = getAdbClient(args.serial);

    try {
      // Get the focused activity using dumpsys
      const result = await adb.shell('dumpsys activity activities | grep mResumedActivity');

      if (!result.success || !result.output) {
        // Try alternative method
        const altResult = await adb.shell('dumpsys window | grep mCurrentFocus');

        if (!altResult.success || !altResult.output) {
          return {
            success: false,
            error: 'Could not determine current activity',
          };
        }

        // Parse mCurrentFocus output
        const focusMatch = altResult.output.match(WINDOW_FOCUS_RE);
        if (focusMatch) {
          const componentName = focusMatch[1];
          const parts = componentName.split('/');

          return {
            success: true,
            packageName: parts[0] || componentName,
            activityName: parts[1] || '',
            componentName,
            serial: args.serial,
          };
        }

        return {
          success: false,
          error: 'Could not parse current focus',
        };
      }

      // Parse mResumedActivity output
      // Format: mResumedActivity: ActivityRecord{xxx u0 com.example/.MainActivity t123}
      const match = result.output.match(ACTIVITY_RECORD_RE);

      if (!match) {
        return {
          success: false,
          error: 'Could not parse activity information',
        };
      }

      const componentName = match[1];
      const parts = componentName.split('/');
      const packageName = parts[0];
      let activityName = parts[1] || '';

      // Handle shorthand notation (e.g., .MainActivity)
      if (activityName.startsWith('.')) {
        activityName = packageName + activityName;
      }

      return {
        success: true,
        packageName,
        activityName,
        componentName,
        serial: args.serial,
      };
    } catch (error: unknown) {
      const err = error as { message?: string };
      return {
        success: false,
        error: err.message || 'Failed to get current activity',
      };
    }
  }
}
