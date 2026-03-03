/**
 * MCP Tool: adb_uninstall
 * Uninstall application from Android device
 */

import { getAdbClient } from '../../adb/adbClient.js';

export const uninstallTool = {
  name: 'adb_uninstall',
  description: 'Uninstall an application from the connected Android device',
  inputSchema: {
    type: 'object' as const,
    properties: {
      packageName: {
        type: 'string',
        description: 'Package name of the app to uninstall (e.g., com.example.app)'
      },
      keepData: {
        type: 'boolean',
        description: 'Keep the app data and cache directories',
        default: false
      },
      serial: {
        type: 'string',
        description: 'Optional device serial to target when multiple Android devices are connected'
      }
    },
    required: ['packageName']
  }
};

export interface UninstallArgs {
  packageName: string;
  keepData?: boolean;
  serial?: string;
}

export async function executeUninstall(args: UninstallArgs): Promise<object> {
  const adb = getAdbClient(args.serial);
  
  try {
    if (!args.packageName) {
      return {
        success: false,
        error: 'Package name is required'
      };
    }
    
    const result = await adb.uninstall(args.packageName, args.keepData);
    
    return {
      success: result.success,
      output: result.output,
      error: result.error,
      packageName: args.packageName,
      serial: args.serial
    };
  } catch (error: unknown) {
    const err = error as { message?: string };
    return {
      success: false,
      error: err.message || 'Uninstall failed'
    };
  }
}
