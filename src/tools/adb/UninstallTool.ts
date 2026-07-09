/**
 * MCP Tool: adb_uninstall
 * Uninstall application from Android device
 */

import { getAdbClient } from '../../adb/adbClient.js';
import type { McpTool } from '../McpTool.js';

export interface UninstallArgs {
  /** Package name of the app to uninstall (e.g. "com.example.app"). */
  packageName: string;
  /** Keep the app data and cache directories. Default: false. */
  keepData?: boolean;
  /** Optional device serial to target when multiple Android devices are connected. */
  serial?: string;
}

/**
 * Implements the `adb_uninstall` MCP tool.
 * Uninstalls an application from the connected Android device via ADB.
 */
export class UninstallTool implements McpTool {
  readonly name = 'adb_uninstall';
  readonly description = 'Uninstall an application from the connected Android device';
  readonly inputSchema = {
    type: 'object' as const,
    properties: {
      packageName: {
        type: 'string',
        description: 'Package name of the app to uninstall (e.g., com.example.app)',
      },
      keepData: {
        type: 'boolean',
        description: 'Keep the app data and cache directories',
        default: false,
      },
      serial: {
        type: 'string',
        description: 'Optional device serial to target when multiple Android devices are connected',
      },
    },
    required: ['packageName'],
  };

  /**
   * MCP entry point — delegates to {@link executeUninstall}.
   * @param args - Raw arguments from the MCP client (validated against inputSchema).
   * @returns Tool result object with `success` boolean and data/error.
   */
  async execute(args: Record<string, unknown>): Promise<object> {
    return this.executeUninstall(args as unknown as UninstallArgs);
  }

  /**
   * Uninstalls the specified app from the connected device.
   * @param args - Typed uninstall arguments.
   * @returns `{ success, output, packageName, ... }` on success, `{ success: false, error }` on failure.
   */
  async executeUninstall(args: UninstallArgs): Promise<object> {
    const adb = getAdbClient(args.serial);

    try {
      if (!args.packageName) {
        return {
          success: false,
          error: 'Package name is required',
        };
      }

      const result = await adb.uninstall(args.packageName, args.keepData);

      return {
        success: result.success,
        output: result.output,
        error: result.error,
        packageName: args.packageName,
        serial: args.serial,
      };
    } catch (error: unknown) {
      const err = error as { message?: string };
      return {
        success: false,
        error: err.message || 'Uninstall failed',
      };
    }
  }
}
