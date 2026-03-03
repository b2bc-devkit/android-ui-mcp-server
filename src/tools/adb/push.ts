/**
 * MCP Tool: adb_push
 * Push files to Android device
 */

import { getAdbClient } from '../../adb/adbClient.js';

export const pushTool = {
  name: 'adb_push',
  description: 'Push a file from the local machine to the connected Android device',
  inputSchema: {
    type: 'object' as const,
    properties: {
      localPath: {
        type: 'string',
        description: 'Local path of the file to push'
      },
      remotePath: {
        type: 'string',
        description: 'Remote path on the device where the file should be saved'
      },
      serial: {
        type: 'string',
        description: 'Optional device serial to target when multiple Android devices are connected'
      }
    },
    required: ['localPath', 'remotePath']
  }
};

export interface PushArgs {
  localPath: string;
  remotePath: string;
  serial?: string;
}

export async function executePush(args: PushArgs): Promise<object> {
  const adb = getAdbClient(args.serial);
  
  try {
    if (!args.localPath || !args.remotePath) {
      return {
        success: false,
        error: 'Both localPath and remotePath are required'
      };
    }
    
    const result = await adb.push(args.localPath, args.remotePath);
    
    return {
      success: result.success,
      output: result.output,
      error: result.error,
      localPath: args.localPath,
      remotePath: args.remotePath,
      serial: args.serial
    };
  } catch (error: unknown) {
    const err = error as { message?: string };
    return {
      success: false,
      error: err.message || 'Push failed'
    };
  }
}
