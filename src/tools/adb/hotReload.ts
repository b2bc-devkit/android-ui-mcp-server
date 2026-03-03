/**
 * MCP Tool: adb_hot_reload
 * Hot reload an app with a rebuilt APK without uninstalling, then close and relaunch it
 */

import { getAdbClient } from '../../adb/adbClient.js';

export const hotReloadTool = {
  name: 'adb_hot_reload',
  description: 'Hot reload a rebuilt APK on the device, preserving app data and permissions, then close and relaunch the app',
  inputSchema: {
    type: 'object' as const,
    properties: {
      apkPath: {
        type: 'string',
        description: 'Path to the rebuilt APK file to deploy'
      },
      packageName: {
        type: 'string',
        description: 'Package name of the app (required for closing and relaunching)',
        default: ''
      },
      serial: {
        type: 'string',
        description: 'Optional device serial to target when multiple Android devices are connected'
      }
    },
    required: ['apkPath', 'packageName']
  }
};

export interface HotReloadArgs {
  apkPath: string;
  packageName: string;
  serial?: string;
}

export async function executeHotReload(args: HotReloadArgs): Promise<object> {
  const adb = getAdbClient(args.serial);
  
  try {
    if (!args.apkPath) {
      return {
        success: false,
        error: 'APK path is required'
      };
    }

    if (!args.packageName) {
      return {
        success: false,
        error: 'Package name is required for hot reload (needed to close and relaunch the app)'
      };
    }
    
    // Step 1: Force stop the app
    const stopResult = await adb.shell(`am force-stop ${args.packageName}`);
    if (!stopResult.success) {
      return {
        success: false,
        error: `Failed to stop app: ${stopResult.error}`,
        stage: 'stop'
      };
    }
    
    // Step 2: Hot reload uses -r flag for force reinstall, preserving data and permissions
    const installResult = await adb.install(args.apkPath, {
      reinstall: true,
      grantPermissions: false
    });
    
    if (!installResult.success) {
      return {
        success: false,
        output: installResult.output,
        error: installResult.error || 'Installation failed',
        stage: 'install',
        apkPath: args.apkPath,
        packageName: args.packageName
      };
    }
    
    // Step 3: Relaunch the app
    const launchResult = await adb.launchApp(args.packageName);
    if (!launchResult.success) {
      return {
        success: false,
        error: `Failed to launch app: ${launchResult.error}`,
        stage: 'launch',
        note: 'App was updated but failed to launch. You can manually launch it.'
      };
    }
    
    return {
      success: true,
      message: 'Hot reload completed successfully',
      stages: {
        stopped: true,
        installed: true,
        launched: true
      },
      apkPath: args.apkPath,
      packageName: args.packageName,
      serial: args.serial,
      note: 'App data and permissions preserved. App stopped, reinstalled, and relaunched.'
    };
  } catch (error: unknown) {
    const err = error as { message?: string };
    return {
      success: false,
      error: err.message || 'Hot reload failed'
    };
  }
}
