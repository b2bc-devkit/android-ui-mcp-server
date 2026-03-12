/**
 * MCP Tool: launchApp
 * Launch an Android application by package name
 */

import { getUiAutomatorBridge } from '../../ui/uiAutomatorBridge.js';

export const launchAppTool = {
  name: 'ui_launchApp',
  description: `Launch an Android application by its package name.

Common package names:
- Settings: com.android.settings
- Chrome: com.android.chrome
- Play Store: com.android.vending
- Camera: com.android.camera
- Calculator: com.android.calculator2
- Gmail: com.google.android.gm
- YouTube: com.google.android.youtube
- Maps: com.google.android.apps.maps

To find package names, you can use: adb shell pm list packages`,
  inputSchema: {
    type: 'object' as const,
    properties: {
      packageName: {
        type: 'string',
        description: 'The package name of the app to launch (e.g., com.android.settings)'
      },
      waitForLaunch: {
        type: 'boolean',
        description: 'Wait for the app to fully launch before returning (default: true)',
        default: true
      }
    },
    required: ['packageName']
  }
};

export interface LaunchAppArgs {
  packageName: string;
  waitForLaunch?: boolean;
}

export async function executeLaunchApp(args: LaunchAppArgs): Promise<object> {
  const bridge = getUiAutomatorBridge();
  
  try {
    if (!args.packageName) {
      return {
        success: false,
        error: 'Package name is required'
      };
    }
    
    // Validate package name format
    if (!args.packageName.includes('.')) {
      return {
        success: false,
        error: 'Invalid package name format. Package names should be like: com.example.app',
        packageName: args.packageName
      };
    }
    
    const result = await bridge.launchApp(args.packageName);

    const rawOutput = (result.output || result.error || '').trim();

    // monkey reports failure via "Events injected: 0" even when exit code is 0
    const eventsMatch = rawOutput.match(/Events injected:\s*(\d+)/i);
    const injectedCount = eventsMatch ? parseInt(eventsMatch[1], 10) : -1;
    const monkeyFailed = !result.success || injectedCount === 0;

    if (monkeyFailed) {
      const unknownPkg = /unknown package/i.test(rawOutput) || /does not exist/i.test(rawOutput);
      return {
        success: false,
        error: unknownPkg
          ? `App '${args.packageName}' is not installed on the device.`
          : `Failed to launch '${args.packageName}'. The app may not be installed or has no launcher activity.`,
        packageName: args.packageName,
        hint: 'Use adb_getAppInfo to check if the package exists, or adb_install to install it.',
        rawOutput: rawOutput || undefined
      };
    }
    
    return {
      success: true,
      message: `Launched ${args.packageName}`,
      packageName: args.packageName,
      output: result.output
    };
  } catch (error: unknown) {
    const err = error as { message?: string };
    return {
      success: false,
      error: err.message || 'Launch failed',
      packageName: args.packageName
    };
  }
}
