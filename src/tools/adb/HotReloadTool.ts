/**
 * MCP Tool: adb_hot_reload
 * Hot reload an app with a rebuilt APK without uninstalling, then close and relaunch it
 */

import { getAdbClient } from '../../adb/adbClient.js';
import { getToolInvocationContext } from '../invocationContext.js';
import type { McpTool } from '../McpTool.js';
import { reportToolProgress } from '../toolProgress.js';

// Module-level APK path cache — remembers the last used APK path so it can be omitted on repeat calls
let cachedApkPath: string | null = null;
// Module-level package name cache
let cachedPackageName: string | null = null;

export interface HotReloadArgs {
  /** Path to the rebuilt APK file to deploy. Cached for subsequent calls. */
  apkPath?: string;
  /** Package name of the app (required on first call; cached for subsequent calls). */
  packageName?: string;
  /** Optional device serial to target when multiple Android devices are connected. */
  serial?: string;
}

/**
 * Implements the `adb_hot_reload` MCP tool.
 * Hot-reloads a rebuilt APK on the device, preserving app data and permissions, then relaunches the app.
 */
export class HotReloadTool implements McpTool {
  readonly name = 'adb_hot_reload';
  readonly description =
    `Hot reload a rebuilt APK on the device, preserving app data and permissions, then close and relaunch the app.

The tool caches the last used apkPath and packageName in-memory for the lifetime of the MCP server session. On repeated calls within the same session you can omit both and the cached values will be reused — just call adb_hot_reload with no args after the first call.

IMPORTANT: The cache is reset when the MCP server restarts. Always provide apkPath and packageName on the first call of a new session.`;
  readonly inputSchema = {
    type: 'object' as const,
    properties: {
      apkPath: {
        type: 'string',
        description:
          'Path to the rebuilt APK file to deploy. Optional if previously provided — the last used path is cached automatically.',
      },
      packageName: {
        type: 'string',
        description:
          'Package name of the app (required on first call; cached for subsequent calls)',
        default: '',
      },
      serial: {
        type: 'string',
        description: 'Optional device serial to target when multiple Android devices are connected',
      },
    },
    required: [],
  };

  /**
   * MCP entry point — delegates to {@link executeHotReload}.
   * @param args - Raw arguments from the MCP client (validated against inputSchema).
   * @returns Tool result object with `success` boolean and data/error.
   */
  async execute(args: Record<string, unknown>): Promise<object> {
    return this.executeHotReload(args as unknown as HotReloadArgs);
  }

  /**
   * Hot-reloads the app on the connected device in three stages: stop, reinstall, relaunch.
   * Caches apkPath and packageName for subsequent calls within the same session.
   * @param args - Typed hot reload arguments.
   * @returns `{ success, message, stages, ... }` on success, `{ success: false, error }` on failure.
   */
  async executeHotReload(args: HotReloadArgs): Promise<object> {
    const adb = getAdbClient(args.serial);
    const ctx = getToolInvocationContext();

    // Resolve apkPath and packageName from args or cache
    const apkPath = args.apkPath?.trim() || cachedApkPath;
    const packageName = args.packageName?.trim() || cachedPackageName;

    try {
      if (!apkPath) {
        return {
          success: false,
          error:
            'APK path is required. Provide apkPath on the first call of this session — it is cached in-memory and resets when the MCP server restarts.',
        };
      }

      if (!packageName) {
        return {
          success: false,
          error:
            'Package name is required. Provide packageName on the first call of this session — it is cached in-memory and resets when the MCP server restarts.',
        };
      }

      // Step 1: Force stop the app
      if (ctx) {
        reportToolProgress({
          invocationId: ctx.id,
          toolName: 'adb_hot_reload',
          stage: 'stopping',
          transferredBytes: 0,
          totalBytes: 0,
          startedAt: ctx.startedAt,
        });
      }
      const stopResult = await adb.shell(`am force-stop ${packageName}`);
      if (!stopResult.success) {
        return {
          success: false,
          error: `Failed to stop app: ${stopResult.error}`,
          stage: 'stop',
        };
      }

      // Step 2: Hot reload uses -r flag for force reinstall, preserving data and permissions
      const onProgress = ctx
        ? (transferred: number, total: number) => {
            reportToolProgress({
              invocationId: ctx.id,
              toolName: 'adb_hot_reload',
              stage: 'transferring',
              transferredBytes: transferred,
              totalBytes: total,
              startedAt: ctx.startedAt,
            });
          }
        : undefined;
      const installResult = await adb.install(apkPath, {
        reinstall: true,
        grantPermissions: false,
        onProgress,
      });

      if (!installResult.success) {
        return {
          success: false,
          output: installResult.output,
          error: installResult.error || 'Installation failed',
          stage: 'install',
          apkPath,
          packageName,
        };
      }

      // Cache successful path + package after install
      cachedApkPath = apkPath;
      cachedPackageName = packageName;

      // Step 3: Relaunch the app
      if (ctx) {
        reportToolProgress({
          invocationId: ctx.id,
          toolName: 'adb_hot_reload',
          stage: 'launching',
          transferredBytes: 0,
          totalBytes: 0,
          startedAt: ctx.startedAt,
        });
      }
      const launchResult = await adb.launchApp(packageName);
      if (!launchResult.success) {
        return {
          success: false,
          error: `Failed to launch app: ${launchResult.error}`,
          stage: 'launch',
          note: 'App was updated but failed to launch. You can manually launch it.',
        };
      }

      return {
        success: true,
        message: 'Hot reload completed successfully',
        stages: {
          stopped: true,
          installed: true,
          launched: true,
        },
        installLog: installResult.output,
        apkPath,
        packageName,
        serial: args.serial,
        note: 'App data and permissions preserved. App stopped, reinstalled, and relaunched.',
        cachedForNextCall: true,
      };
    } catch (error: unknown) {
      const err = error as { message?: string };
      return {
        success: false,
        error: err.message || 'Hot reload failed',
      };
    }
  }
}
