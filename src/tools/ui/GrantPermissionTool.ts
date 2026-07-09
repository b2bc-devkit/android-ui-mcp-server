/**
 * MCP Tool: ui_grantPermission
 * Grant an Android runtime permission to an app via ADB shell pm grant.
 */

import { getAdbClient } from '../../adb/adbClient.js';
import type { McpTool } from '../McpTool.js';

const PM_GRANT_FAILURE_RE = /exception|error|failure|not a changeable permission/i;

export interface GrantPermissionArgs {
  /** Package name of the app, e.g. `com.example.myapp`. */
  packageName: string;
  /** Full Android permission name, e.g. `android.permission.CAMERA`. */
  permission: string;
  /** Optional device serial when multiple devices are connected. */
  serial?: string;
}

/**
 * Implements the `ui_grantPermission` MCP tool.
 * Grants an Android runtime permission to an installed app via `adb shell pm grant`.
 */
export class GrantPermissionTool implements McpTool {
  readonly name = 'ui_grantPermission';
  readonly description = `Grant an Android runtime permission to an installed app.

Uses "adb shell pm grant <package> <permission>" under the hood.
Requires the app to have declared the permission in its AndroidManifest.xml.

Common permission names:
- android.permission.CAMERA
- android.permission.RECORD_AUDIO
- android.permission.READ_EXTERNAL_STORAGE
- android.permission.WRITE_EXTERNAL_STORAGE
- android.permission.ACCESS_FINE_LOCATION
- android.permission.ACCESS_COARSE_LOCATION
- android.permission.READ_CONTACTS
- android.permission.WRITE_CONTACTS
- android.permission.READ_CALL_LOG
- android.permission.POST_NOTIFICATIONS (Android 13+)

To revoke a permission use adb_setPermission with action: revoke.`;
  readonly inputSchema = {
    type: 'object' as const,
    properties: {
      packageName: {
        type: 'string',
        description: 'Package name of the app, e.g. "com.example.myapp"',
      },
      permission: {
        type: 'string',
        description: 'Full permission name, e.g. "android.permission.CAMERA"',
      },
      serial: {
        type: 'string',
        description: 'Optional device serial when multiple devices are connected',
      },
    },
    required: ['packageName', 'permission'],
  };

  /**
   * MCP entry point — delegates to {@link executeGrantPermission}.
   * @param args - Raw arguments from the MCP client (validated against inputSchema).
   * @returns Tool result object with `success` boolean and confirmation/error.
   */
  async execute(args: Record<string, unknown>): Promise<object> {
    return this.executeGrantPermission(args as unknown as GrantPermissionArgs);
  }

  /**
   * Performs the permission grant on the device.
   * Validates that packageName and permission are non-empty, then runs `pm grant`
   * via ADB shell. Checks the output for error indicators (exception/error/failure)
   * since `pm grant` may return success even on failure.
   * @param args - Typed grant-permission arguments.
   * @returns Grant confirmation with package and permission, or error with hints.
   */
  async executeGrantPermission(args: GrantPermissionArgs): Promise<object> {
    const adb = getAdbClient(args.serial);

    const pkg = args.packageName.trim();
    const perm = args.permission.trim();

    if (!pkg) {
      return { success: false, error: 'packageName is required' };
    }
    if (!perm) {
      return { success: false, error: 'permission is required' };
    }

    try {
      const result = await adb.shell(`pm grant ${pkg} ${perm}`);

      if (!result.success) {
        return {
          success: false,
          error: result.error || 'pm grant failed',
          packageName: pkg,
          permission: perm,
          hint: 'Check that the app declares this permission in AndroidManifest.xml and that it is a runtime permission.',
        };
      }

      const output = (result.output || '').trim();
      const failed = PM_GRANT_FAILURE_RE.test(output);

      if (failed) {
        return {
          success: false,
          error: output || 'pm grant returned an error',
          packageName: pkg,
          permission: perm,
        };
      }

      return {
        success: true,
        message: `Permission granted: ${perm} → ${pkg}`,
        packageName: pkg,
        permission: perm,
        output: output || undefined,
      };
    } catch (error) {
      return {
        success: false,
        // biome-ignore lint/nursery/noBaseToString: String() on unknown error is intentional
        error: error instanceof Error ? error.message : String(error),
        packageName: pkg,
        permission: perm,
      };
    }
  }
}
