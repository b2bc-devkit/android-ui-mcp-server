/**
 * MCP Tool: adb_install
 * Install APK on Android device
 */

import { getAdbClient } from '../../adb/adbClient.js';
import { getToolInvocationContext } from '../invocationContext.js';
import { reportToolProgress } from '../toolProgress.js';

export const installTool = {
  name: 'adb_install',
  description: 'Install an APK file on the connected Android device',
  inputSchema: {
    type: 'object' as const,
    properties: {
      apkPath: {
        type: 'string',
        description: 'Path to the APK file to install'
      },
      reinstall: {
        type: 'boolean',
        description: 'Reinstall the app if already installed (keeps data)',
        default: false
      },
      grantPermissions: {
        type: 'boolean',
        description: 'Grant all runtime permissions during install',
        default: false
      },
      serial: {
        type: 'string',
        description: 'Optional device serial to target when multiple Android devices are connected'
      }
    },
    required: ['apkPath']
  }
};

export interface InstallArgs {
  apkPath: string;
  reinstall?: boolean;
  grantPermissions?: boolean;
  serial?: string;
}

export async function executeInstall(args: InstallArgs): Promise<object> {
  const adb = getAdbClient(args.serial);
  const ctx = getToolInvocationContext();
  const onProgress = ctx
    ? (transferred: number, total: number) => {
        reportToolProgress({
          invocationId: ctx.id,
          toolName: 'adb_install',
          stage: 'transferring',
          transferredBytes: transferred,
          totalBytes: total,
          startedAt: ctx.startedAt
        });
      }
    : undefined;
  
  try {
    if (!args.apkPath) {
      return {
        success: false,
        error: 'APK path is required'
      };
    }
    
    const result = await adb.install(args.apkPath, {
      reinstall: args.reinstall,
      grantPermissions: args.grantPermissions,
      onProgress
    });
    
    return {
      success: result.success,
      output: result.output,
      error: result.error,
      apkPath: args.apkPath,
      serial: args.serial
    };
  } catch (error: unknown) {
    const err = error as { message?: string };
    return {
      success: false,
      error: err.message || 'Install failed'
    };
  }
}
