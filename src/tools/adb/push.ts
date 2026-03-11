/**
 * MCP Tool: adb_push
 * Push files to Android device
 */

import { getAdbClient } from '../../adb/adbClient.js';
import { getToolInvocationContext } from '../invocationContext.js';
import { reportToolProgress } from '../toolProgress.js';

export const pushTool = {
  name: 'adb_push',
  description: 'Push a file from the local machine to the connected Android device',
  inputSchema: {
    type: 'object' as const,
    properties: {
      source: {
        type: 'string',
        description: 'Local path of the file to push'
      },
      destination: {
        type: 'string',
        description: 'Remote path on the device where the file should be saved'
      },
      serial: {
        type: 'string',
        description: 'Optional device serial to target when multiple Android devices are connected'
      }
    },
    required: ['source', 'destination']
  }
};

export interface PushArgs {
  source: string;
  destination: string;
  serial?: string;
}

export async function executePush(args: PushArgs): Promise<object> {
  const adb = getAdbClient(args.serial);
  const ctx = getToolInvocationContext();
  const onProgress = ctx
    ? (transferred: number, total: number) => {
        reportToolProgress({
          invocationId: ctx.id,
          toolName: 'adb_push',
          stage: 'transferring',
          transferredBytes: transferred,
          totalBytes: total,
          startedAt: ctx.startedAt
        });
      }
    : undefined;
  
  try {
    if (!args.source || !args.destination) {
      return {
        success: false,
        error: 'Both source and destination are required'
      };
    }
    
    const result = await adb.push(args.source, args.destination, onProgress);
    
    return {
      success: result.success,
      output: result.output,
      error: result.error,
      source: args.source,
      destination: args.destination,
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
