/**
 * MCP Tool: adb_pull
 * Pull files from Android device
 */

// biome-ignore lint/performance/noNamespaceImport: Node.js built-in module
import * as fs from 'node:fs';
import { getAdbClient } from '../../adb/adbClient.js';
import type { McpTool } from '../McpTool.js';

export interface PullArgs {
  /** Remote path on the device of the file to pull. */
  remotePath: string;
  /** Local path where the file should be saved. */
  localPath: string;
  /** Optional device serial to target when multiple Android devices are connected. */
  serial?: string;
}

/**
 * Implements the `adb_pull` MCP tool.
 * Pulls a file from the connected Android device to the local machine via ADB.
 */
export class PullTool implements McpTool {
  readonly name = 'adb_pull';
  readonly description = 'Pull a file from the connected Android device to the local machine';
  readonly inputSchema = {
    type: 'object' as const,
    properties: {
      remotePath: {
        type: 'string',
        description: 'Remote path on the device of the file to pull',
      },
      localPath: {
        type: 'string',
        description: 'Local path where the file should be saved',
      },
      serial: {
        type: 'string',
        description: 'Optional device serial to target when multiple Android devices are connected',
      },
    },
    required: ['remotePath', 'localPath'],
  };

  /**
   * MCP entry point — delegates to {@link executePull}.
   * @param args - Raw arguments from the MCP client (validated against inputSchema).
   * @returns Tool result object with `success` boolean and data/error.
   */
  async execute(args: Record<string, unknown>): Promise<object> {
    return this.executePull(args as unknown as PullArgs);
  }

  /**
   * Pulls a file from the connected device to the local filesystem.
   * Reports bytes transferred by stat-ing the local file after completion.
   * @param args - Typed pull arguments.
   * @returns `{ success, output, bytesTransferred, ... }` on success, `{ success: false, error }` on failure.
   */
  async executePull(args: PullArgs): Promise<object> {
    const adb = getAdbClient(args.serial);

    try {
      if (!args.remotePath || !args.localPath) {
        return {
          success: false,
          error: 'Both remotePath and localPath are required',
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
        serial: args.serial,
      };
    } catch (error: unknown) {
      const err = error as { message?: string };
      return {
        success: false,
        error: err.message || 'Pull failed',
      };
    }
  }
}
