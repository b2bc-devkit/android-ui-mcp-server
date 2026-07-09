/**
 * MCP Tool: launchApp
 * Launch an Android application by package name
 */

import { getUiAutomatorBridge } from '../../ui/uiAutomatorBridge.js';
import type { McpTool } from '../McpTool.js';

const EVENTS_INJECTED_RE = /Events injected:\s*(\d+)/i;
const UNKNOWN_PACKAGE_RE = /unknown package/i;
const DOES_NOT_EXIST_RE = /does not exist/i;

export interface LaunchAppArgs {
  /** The package name of the app to launch (e.g., com.android.settings). */
  packageName: string;
  /** Wait for the app to fully launch before returning (default: true). */
  waitForLaunch?: boolean;
}

/**
 * Implements the `ui_launchApp` MCP tool.
 * Launches an Android application by its package name using the UIAutomator bridge.
 */
export class LaunchAppTool implements McpTool {
  readonly name = 'ui_launchApp';
  readonly description = `Launch an Android application by its package name.

Common package names:
- Settings: com.android.settings
- Chrome: com.android.chrome
- Play Store: com.android.vending
- Camera: com.android.camera
- Calculator: com.android.calculator2
- Gmail: com.google.android.gm
- YouTube: com.google.android.youtube
- Maps: com.google.android.apps.maps

To find package names, you can use: adb shell pm list packages`;
  readonly inputSchema = {
    type: 'object' as const,
    properties: {
      packageName: {
        type: 'string',
        description: 'The package name of the app to launch (e.g., com.android.settings)',
      },
      waitForLaunch: {
        type: 'boolean',
        description: 'Wait for the app to fully launch before returning (default: true)',
        default: true,
      },
    },
    required: ['packageName'],
  };

  /**
   * MCP entry point — delegates to {@link executeLaunchApp}.
   * @param args - Raw arguments from the MCP client (validated against inputSchema).
   * @returns Tool result object with `success` boolean and data/error.
   */
  async execute(args: Record<string, unknown>): Promise<object> {
    return this.executeLaunchApp(args as unknown as LaunchAppArgs);
  }

  /**
   * Launches the specified Android application on the device.
   * @param args - Typed launch-app arguments.
   * @returns Launch result or error.
   */
  async executeLaunchApp(args: LaunchAppArgs): Promise<object> {
    const bridge = getUiAutomatorBridge();

    try {
      if (!args.packageName) {
        return {
          success: false,
          error: 'Package name is required',
        };
      }

      // Validate package name format
      if (!args.packageName.includes('.')) {
        return {
          success: false,
          error: 'Invalid package name format. Package names should be like: com.example.app',
          packageName: args.packageName,
        };
      }

      const result = await bridge.launchApp(args.packageName);

      const rawOutput = (result.output || result.error || '').trim();

      // monkey reports failure via "Events injected: 0" even when exit code is 0
      const eventsMatch = rawOutput.match(EVENTS_INJECTED_RE);
      const injectedCount = eventsMatch ? parseInt(eventsMatch[1], 10) : -1;
      const monkeyFailed = !result.success || injectedCount === 0;

      if (monkeyFailed) {
        const unknownPkg = UNKNOWN_PACKAGE_RE.test(rawOutput) || DOES_NOT_EXIST_RE.test(rawOutput);
        return {
          success: false,
          error: unknownPkg
            ? `App '${args.packageName}' is not installed on the device.`
            : `Failed to launch '${args.packageName}'. The app may not be installed or has no launcher activity.`,
          packageName: args.packageName,
          hint: 'Use adb_getAppInfo to check if the package exists, or adb_install to install it.',
          rawOutput: rawOutput || undefined,
        };
      }

      return {
        success: true,
        message: `Launched ${args.packageName}`,
        packageName: args.packageName,
        output: result.output,
      };
    } catch (error: unknown) {
      const err = error as { message?: string };
      return {
        success: false,
        error: err.message || 'Launch failed',
        packageName: args.packageName,
      };
    }
  }
}
