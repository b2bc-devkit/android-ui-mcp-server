/**
 * MCP Tool: adb_install
 * Install APK on Android device
 */

import { getAdbClient } from '../../adb/adbClient.js';
import { getToolInvocationContext } from '../invocationContext.js';
import type { McpTool } from '../McpTool.js';
import { reportToolProgress } from '../toolProgress.js';

export interface InstallArgs {
  /** Path to the APK file to install on the device. */
  apkPath: string;
  /** Reinstall the app if already installed (keeps data). Default: false. */
  reinstall?: boolean;
  /** Grant all runtime permissions during install. Default: false. */
  grantPermissions?: boolean;
  /** Optional device serial to target when multiple Android devices are connected. */
  serial?: string;
}

/**
 * Implements the `adb_install` MCP tool.
 * Installs an APK file on the connected Android device via ADB.
 */
export class InstallTool implements McpTool {
  readonly name = 'adb_install';
  readonly description = 'Install an APK file on the connected Android device';
  readonly inputSchema = {
    type: 'object' as const,
    properties: {
      apkPath: {
        type: 'string',
        description: 'Path to the APK file to install',
      },
      reinstall: {
        type: 'boolean',
        description: 'Reinstall the app if already installed (keeps data)',
        default: false,
      },
      grantPermissions: {
        type: 'boolean',
        description: 'Grant all runtime permissions during install',
        default: false,
      },
      serial: {
        type: 'string',
        description: 'Optional device serial to target when multiple Android devices are connected',
      },
    },
    required: ['apkPath'],
  };

  /**
   * MCP entry point — delegates to {@link executeInstall}.
   * @param args - Raw arguments from the MCP client (validated against inputSchema).
   * @returns Tool result object with `success` boolean and data/error.
   */
  async execute(args: Record<string, unknown>): Promise<object> {
    return this.executeInstall(args as unknown as InstallArgs);
  }

  /**
   * Installs the APK on the connected device with progress reporting.
   * @param args - Typed install arguments.
   * @returns `{ success, output, apkPath, ... }` on success, `{ success: false, error }` on failure.
   */
  async executeInstall(args: InstallArgs): Promise<object> {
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
            startedAt: ctx.startedAt,
          });
        }
      : undefined;

    try {
      if (!args.apkPath) {
        return {
          success: false,
          error: 'APK path is required',
        };
      }

      const result = await adb.install(args.apkPath, {
        reinstall: args.reinstall,
        grantPermissions: args.grantPermissions,
        onProgress,
      });

      return {
        success: result.success,
        output: result.output,
        error: result.error,
        apkPath: args.apkPath,
        serial: args.serial,
      };
    } catch (error: unknown) {
      const err = error as { message?: string };
      return {
        success: false,
        error: err.message || 'Install failed',
      };
    }
  }
}
