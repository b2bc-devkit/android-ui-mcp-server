/**
 * MCP Tool: adb_pull
 * Pull files from Android device
 */

import { getAdbClient } from '../../adb/adbClient.js';
import * as fs from 'fs';

export const pullTool = {
  name: 'adb_pull',
  description: 'Pull a file from the connected Android device to the local machine',
  inputSchema: {
    type: 'object' as const,
    properties: {
      remotePath: {
        type: 'string',
        description: 'Remote path on the device of the file to pull'
      },
      localPath: {
        type: 'string',
        description: 'Local path where the file should be saved'
      },
      serial: {
        type: 'string',
        description: 'Optional device serial to target when multiple Android devices are connected'
      }
    },
    required: ['remotePath', 'localPath']
  }
};

export interface PullArgs {
  remotePath: string;
  localPath: string;
  serial?: string;
}

export async function executePull(args: PullArgs): Promise<object> {
  const adb = getAdbClient(args.serial);
  
  try {
    if (!args.remotePath || !args.localPath) {
      return {
        success: false,
        error: 'Both remotePath and localPath are required'
      };
    }
    
    const result = await adb.pull(args.remotePath, args.localPath);

    let bytesTransferred: number | undefined;
    if (result.success) {
      try {
        bytesTransferred = fs.statSync(args.localPath).size;
      } catch {
        // ignore - file stat is best-effort
      }
    }
    
    return {
      success: result.success,
      output: result.output,
      ...(result.success ? { bytesTransferred } : { error: result.error }),
      remotePath: args.remotePath,
      localPath: args.localPath,
      serial: args.serial
    };
  } catch (error: unknown) {
    const err = error as { message?: string };
    return {
      success: false,
      error: err.message || 'Pull failed'
    };
  }
}
