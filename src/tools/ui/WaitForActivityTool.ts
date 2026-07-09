/**
 * MCP Tool: ui_waitForActivity
 * Wait for a specific activity to become active
 */

import { getAdbClient } from '../../adb/adbClient.js';
import type { McpTool } from '../McpTool.js';

const ACTIVITY_RECORD_RE = /ActivityRecord\{[^}]+ u\d+ ([^\s}]+)/;
const WINDOW_FOCUS_RE = /Window\{[^}]+ ([^\s}]+)\}/;

export interface WaitForActivityArgs {
  /** Activity name to wait for (partial match supported). Optional if packageName is provided. */
  activityName?: string;
  /** Alias for activityName. If both are provided, activityName takes precedence. */
  activity?: string;
  /** Package name to wait for. If activityName is omitted, matches any activity from this package. */
  packageName?: string;
  /** Maximum time to wait in milliseconds (default: 10000). */
  timeout?: number;
  /** How often to check in milliseconds (default: 500). */
  pollInterval?: number;
  /** Optional device serial when multiple devices are connected. */
  serial?: string;
}

/**
 * Gets the currently focused/foreground activity on the device via `dumpsys`.
 * Tries `mResumedActivity` first, then falls back to `mCurrentFocus`.
 * @param adb - The ADB client instance.
 * @returns The current activity component string (e.g., "com.pkg/.Activity") or null if not found.
 */
async function getCurrentActivity(adb: ReturnType<typeof getAdbClient>): Promise<string | null> {
  const result = await adb.shell('dumpsys activity activities | grep mResumedActivity');

  if (result.success && result.output) {
    const match = result.output.match(ACTIVITY_RECORD_RE);
    if (match) {
      return match[1];
    }
  }

  // Try alternative method
  const altResult = await adb.shell('dumpsys window | grep mCurrentFocus');
  if (altResult.success && altResult.output) {
    const focusMatch = altResult.output.match(WINDOW_FOCUS_RE);
    if (focusMatch) {
      return focusMatch[1];
    }
  }

  return null;
}

/**
 * Implements the `ui_waitForActivity` MCP tool.
 * Polls the device until a specific Activity becomes the foreground activity, or times out.
 */
export class WaitForActivityTool implements McpTool {
  readonly name = 'ui_waitForActivity';
  readonly description = `Wait for a specific Android Activity to become the foreground activity.

Useful for:
- Waiting after login for the main screen
- Confirming navigation completed
- Synchronizing test steps with app state

If activityName is omitted, provide packageName to wait for any activity from that package.`;
  readonly inputSchema = {
    type: 'object' as const,
    properties: {
      activityName: {
        type: 'string',
        description:
          'Activity name to wait for (partial match supported). Optional if packageName is provided. Alias: activity.',
      },
      activity: {
        type: 'string',
        description: 'Alias for activityName. If both are provided, activityName takes precedence.',
      },
      packageName: {
        type: 'string',
        description:
          'Package name to wait for (e.g., "com.example.app"). If activityName is omitted, matches any activity from this package.',
      },
      timeout: {
        type: 'number',
        description: 'Maximum time to wait in milliseconds (default: 10000)',
      },
      pollInterval: {
        type: 'number',
        description: 'How often to check in milliseconds (default: 500)',
      },
      serial: {
        type: 'string',
        description: 'Optional device serial to target when multiple Android devices are connected',
      },
    },
    required: [],
  };

  /**
   * MCP entry point — delegates to {@link executeWaitForActivity}.
   * @param args - Raw arguments from the MCP client (validated against inputSchema).
   * @returns Tool result object with `success` boolean and data/error.
   */
  async execute(args: Record<string, unknown>): Promise<object> {
    return this.executeWaitForActivity(args as unknown as WaitForActivityArgs);
  }

  /**
   * Polls the device until the target activity becomes foreground or the timeout is reached.
   * @param args - Typed wait-for-activity arguments.
   * @returns Activity match result or timeout error.
   */
  async executeWaitForActivity(args: WaitForActivityArgs): Promise<object> {
    const adb = getAdbClient(args.serial);
    const timeout = args.timeout || 10000;
    const pollInterval = args.pollInterval || 500;
    const startTime = Date.now();

    // Resolve activityName: prefer explicit activityName, fall back to activity alias
    const rawActivityName = args.activityName || args.activity;

    // Normalize short format: "com.pkg/.SomeActivity" → "com.pkg/com.pkg.SomeActivity"
    // When the component after "/" starts with ".", it is a relative class path that needs
    // to be expanded with the package name prefix (same as `am start -n` resolves it).
    let activityName = rawActivityName;
    if (activityName?.includes('/.')) {
      const slashIdx = activityName.indexOf('/.');
      const pkg = activityName.slice(0, slashIdx);
      const relClass = activityName.slice(slashIdx + 1); // starts with '.'
      activityName = `${pkg}/${pkg}${relClass}`;
    }

    if (!activityName && !args.packageName) {
      return {
        success: false,
        error: 'Provide at least one of: activityName (or its alias activity) or packageName',
      };
    }

    try {
      while (Date.now() - startTime < timeout) {
        // biome-ignore lint/performance/noAwaitInLoops: sequential polling required
        const currentActivity = await getCurrentActivity(adb);

        if (currentActivity) {
          // When activityName is specified it MUST match — packageName is an additional constraint,
          // not an alternative. This prevents a false-positive where a different activity from the
          // same package satisfies a packageName-only check while the caller is waiting for a
          // specific one.
          const activityOk = !activityName || currentActivity.includes(activityName);
          const packageOk = !args.packageName || currentActivity.startsWith(`${args.packageName}/`);
          if (activityOk && packageOk && (activityName || args.packageName)) {
            return {
              success: true,
              message: `Activity found: ${currentActivity}`,
              activity: currentActivity,
              waitTime: Date.now() - startTime,
              serial: args.serial,
            };
          }
        }

        await new Promise((resolve) => setTimeout(resolve, pollInterval));
      }

      // Timeout - get current activity for debugging
      const finalActivity = await getCurrentActivity(adb);

      return {
        success: false,
        error: `Timeout waiting for ${activityName ?? args.packageName}`,
        timeout,
        currentActivity: finalActivity,
        hint: activityName
          ? `Tip: use activityName (or its alias activity) with a partial name, e.g. "MainActivity" instead of full class path.`
          : undefined,
        serial: args.serial,
      };
    } catch (error: unknown) {
      const err = error as { message?: string };
      return {
        success: false,
        error: err.message || 'Failed to wait for activity',
      };
    }
  }
}
