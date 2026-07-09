/**
 * MCP Tool: adb_push
 * Push files to Android device
 */

import { getAdbClient } from '../../adb/adbClient.js';
import { getToolInvocationContext } from '../invocationContext.js';
import type { McpTool } from '../McpTool.js';
import { reportToolProgress } from '../toolProgress.js';

export interface PushArgs {
  /** Local path of the file to push to the device. */
  localPath: string;
  /** Remote path on the device where the file should be saved. */
  remotePath: string;
  /** Optional device serial to target when multiple Android devices are connected. */
  serial?: string;
}

/**
 * Implements the `adb_push` MCP tool.
 * Pushes a file from the local machine to the connected Android device via ADB.
 */
export class PushTool implements McpTool {
  readonly name = 'adb_push';
  readonly description = 'Push a file from the local machine to the connected Android device';
  readonly inputSchema = {
    type: 'object' as const,
    properties: {
      localPath: {
        type: 'string',
        description: 'Local path of the file to push',
      },
      remotePath: {
        type: 'string',
        description: 'Remote path on the device where the file should be saved',
      },
      serial: {
        type: 'string',
        description: 'Optional device serial to target when multiple Android devices are connected',
      },
    },
    required: ['localPath', 'remotePath'],
  };

  /**
   * MCP entry point — delegates to {@link executePush}.
   * @param args - Raw arguments from the MCP client (validated against inputSchema).
   * @returns Tool result object with `success` boolean and data/error.
   */
  async execute(args: Record<string, unknown>): Promise<object> {
    return this.executePush(args as unknown as PushArgs);
  }

  /**
   * Pushes a file to the connected device with progress reporting.
   * @param args - Typed push arguments.
   * @returns `{ success, output, bytesTransferred, ... }` on success, `{ success: false, error }` on failure.
   */
  async executePush(args: PushArgs): Promise<object> {
    const adb = getAdbClient(args.serial);
    const ctx = getToolInvocationContext();
    let lastTransferred = 0;
    const onProgress = (transferred: number, total: number) => {
      lastTransferred = transferred;
      if (ctx) {
        reportToolProgress({
          invocationId: ctx.id,
          toolName: 'adb_push',
          stage: 'transferring',
          transferredBytes: transferred,
          totalBytes: total,
          startedAt: ctx.startedAt,
        });
      }
    };

    try {
      if (!args.localPath || !args.remotePath) {
        return {
          success: false,
          error: 'Both localPath and remotePath are required',
        };
      }

      const result = await adb.push(args.localPath, args.remotePath, onProgress);

      return {
        success: result.success,
        output: result.output,
        ...(result.success ? { bytesTransferred: lastTransferred } : { error: result.error }),
        localPath: args.localPath,
        remotePath: args.remotePath,
        serial: args.serial,
      };
    } catch (error: unknown) {
      const err = error as { message?: string };
      return {
        success: false,
        error: err.message || 'Push failed',
      };
    }
  }
}
