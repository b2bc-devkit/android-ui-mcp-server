/**
 * MCP Tool: adb_clearAppData
 * Clear app data (storage + cache) using pm clear.
 */

import { getAdbClient } from '../../adb/adbClient.js';
import type { McpTool } from '../McpTool.js';

const SECURITY_EXCEPTION_RE = /SecurityException|Exception/i;
const RUN_AS_FAILURE_RE = /error|unknown package|not debuggable|exception/i;
const PM_CLEAR_SUCCESS_RE = /success/i;

export interface ClearAppDataArgs {
  /** Package name of the app to clear, e.g. "com.example.myapp". */
  packageName: string;
  /** Optional device serial when multiple devices are connected. */
  serial?: string;
}

/**
 * Implements the `adb_clearAppData` MCP tool.
 * Clears an app's user data and cache using "adb shell pm clear".
 */
export class ClearAppDataTool implements McpTool {
  readonly name = 'adb_clearAppData';
  readonly description = `Clear an app's user data and cache using "adb shell pm clear".

Equivalent to going to Settings → Apps → [App] → Clear Storage. The app is
reset to its factory state: all files, databases, SharedPreferences and cache
are deleted. The app remains installed and its permissions are preserved.

Useful for:
- Resetting app state before a test run
- Reproducing first-launch flows
- Forcing re-login or re-onboarding
- Clearing cached data that causes issues

Note: the app will be force-stopped as part of the clear operation.`;
  readonly inputSchema = {
    type: 'object' as const,
    properties: {
      packageName: {
        type: 'string',
        description: 'Package name of the app to clear, e.g. "com.example.myapp"',
      },
      serial: {
        type: 'string',
        description: 'Optional device serial when multiple devices are connected',
      },
    },
    required: ['packageName'],
  };

  /**
   * MCP entry point — delegates to {@link executeClearAppData}.
   * @param args - Raw arguments from the MCP client (validated against inputSchema).
   * @returns Tool result object with `success` boolean and data/error.
   */
  async execute(args: Record<string, unknown>): Promise<object> {
    return this.executeClearAppData(args as unknown as ClearAppDataArgs);
  }

  /**
   * Clears app data on the connected device.
   * Tries `pm clear` first, falls back to run-as for debuggable builds, then opens Settings.
   * @param args - Typed clear app data arguments.
   * @returns `{ success, message, method }` on success, `{ success: false, error }` on failure.
   */
  async executeClearAppData(args: ClearAppDataArgs): Promise<object> {
    const adb = getAdbClient(args.serial);

    const pkg = args.packageName.trim();
    if (!pkg) {
      return { success: false, error: 'packageName is required' };
    }

    try {
      // Force-stop first so files are not held open during clear
      await adb.shell(`am force-stop ${pkg}`);

      const result = await adb.shell(`pm clear ${pkg}`);
      const output = (result.output || '').trim();

      // Android 16+ may raise SecurityException for protected apps
      if (SECURITY_EXCEPTION_RE.test(output) || !result.success) {
        // Attempt run-as clear for debuggable builds (silently fails on release builds)
        const runAsResult = await adb.shell(
          `run-as ${pkg} sh -c 'rm -rf /data/data/${pkg}/cache /data/data/${pkg}/shared_prefs /data/data/${pkg}/databases /data/data/${pkg}/files' 2>&1`,
        );
        const runAsOutput = (runAsResult.output || '').trim();
        const runAsFailed = RUN_AS_FAILURE_RE.test(runAsOutput);

        if (!runAsFailed) {
          return {
            success: true,
            message: `App data cleared via run-as (debuggable build): ${pkg}`,
            packageName: pkg,
            method: 'run-as',
          };
        }

        // Fallback: open Settings → App Details so the user can clear manually
        await adb.shell(
          `am start -a android.settings.APPLICATION_DETAILS_SETTINGS -d package:${pkg}`,
        );
        return {
          success: false,
          error: output || 'pm clear failed (SecurityException)',
          packageName: pkg,
          requiresManualClear: true,
          settingsOpened: true,
          hint: 'App is protected or not debuggable. Settings → App Details opened so you can clear data manually.',
        };
      }

      const succeeded = PM_CLEAR_SUCCESS_RE.test(output);
      if (!succeeded) {
        return {
          success: false,
          error: output || 'pm clear did not return SUCCESS',
          packageName: pkg,
          hint: 'Make sure the package name is correct and the app is installed.',
        };
      }

      return {
        success: true,
        message: `App data cleared: ${pkg}`,
        packageName: pkg,
        method: 'pm-clear',
      };
    } catch (error) {
      return {
        success: false,
        // biome-ignore lint/nursery/noBaseToString: String() on unknown error is intentional
        error: error instanceof Error ? error.message : String(error),
        packageName: pkg,
      };
    }
  }
}
