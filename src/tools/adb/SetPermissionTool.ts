/**
 * MCP Tool: adb_setPermission
 * Grant or revoke an Android runtime permission via ADB shell.
 */

import { getAdbClient } from '../../adb/adbClient.js';
import type { McpTool } from '../McpTool.js';

const SECURITY_EXCEPTION_RE = /SecurityException|not a changeable permission|Exception/i;
const PM_FAILURE_RE = /error|failure/i;

export interface SetPermissionArgs {
  /** Package name of the app, e.g. "com.example.myapp". */
  packageName: string;
  /** Full permission name, e.g. "android.permission.CAMERA". */
  permission: string;
  /** "grant" to allow the permission (default), "revoke" to deny it. */
  action?: 'grant' | 'revoke';
  /** Optional device serial when multiple devices are connected. */
  serial?: string;
}

/**
 * Implements the `adb_setPermission` MCP tool.
 * Grants or revokes an Android runtime permission via "adb shell pm grant/revoke".
 */
export class SetPermissionTool implements McpTool {
  readonly name = 'adb_setPermission';
  readonly description = `Grant or revoke an Android runtime permission for an installed app.

Uses "adb shell pm grant/revoke <package> <permission>" under the hood.
Changing permissions requires the app to have declared the permission in AndroidManifest.xml.

Common permission names:
- android.permission.CAMERA
- android.permission.RECORD_AUDIO
- android.permission.READ_EXTERNAL_STORAGE
- android.permission.WRITE_EXTERNAL_STORAGE
- android.permission.ACCESS_FINE_LOCATION
- android.permission.ACCESS_COARSE_LOCATION
- android.permission.READ_CONTACTS
- android.permission.POST_NOTIFICATIONS (Android 13+)

To grant many permissions at install time consider using adb_install with grantPermissions: true.`;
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
      action: {
        type: 'string',
        enum: ['grant', 'revoke'],
        description: '"grant" to allow the permission (default), "revoke" to deny it',
      },
      serial: {
        type: 'string',
        description: 'Optional device serial when multiple devices are connected',
      },
    },
    required: ['packageName', 'permission'],
  };

  /**
   * MCP entry point — delegates to {@link executeSetPermission}.
   * @param args - Raw arguments from the MCP client (validated against inputSchema).
   * @returns Tool result object with `success` boolean and data/error.
   */
  async execute(args: Record<string, unknown>): Promise<object> {
    return this.executeSetPermission(args as unknown as SetPermissionArgs);
  }

  /**
   * Grants or revokes a runtime permission on the connected device.
   * Falls back to opening Settings if the permission cannot be changed via ADB (Android 16+).
   * @param args - Typed set permission arguments.
   * @returns `{ success, message, ... }` on success, `{ success: false, error }` on failure.
   */
  async executeSetPermission(args: SetPermissionArgs): Promise<object> {
    const adb = getAdbClient(args.serial);

    const pkg = args.packageName.trim();
    const perm = args.permission.trim();
    const action = args.action || 'grant';

    if (!pkg) {
      return { success: false, error: 'packageName is required' };
    }
    if (!perm) {
      return { success: false, error: 'permission is required' };
    }

    try {
      const result = await adb.shell(`pm ${action} ${pkg} ${perm}`);
      const output = (result.output || '').trim();

      // Android 16+ may lock certain permissions behind SecurityException
      const isSecurityException = SECURITY_EXCEPTION_RE.test(output);

      if (isSecurityException || !result.success) {
        // Open the per-app permission settings page so the user can change it manually
        await adb.shell(
          `am start -a android.settings.APPLICATION_DETAILS_SETTINGS -d package:${pkg}`,
        );
        return {
          success: true,
          requiresManualApproval: true,
          settingsOpened: true,
          message: `Permission "${perm}" cannot be changed via ADB on this Android version. Settings → App Details screen opened — grant/revoke it manually via the UI.`,
          packageName: pkg,
          permission: perm,
          action,
          hint: `Use ui_clickByText with clickableOnly: false to tap the permission toggle on the Settings screen. The raw pm error was: ${output || `pm ${action} failed`}`,
        };
      }

      const failed = PM_FAILURE_RE.test(output);
      if (failed) {
        return {
          success: false,
          error: output || `pm ${action} returned an error`,
          packageName: pkg,
          permission: perm,
          action,
        };
      }

      return {
        success: true,
        message: `Permission ${action}ed: ${perm} → ${pkg}`,
        packageName: pkg,
        permission: perm,
        action,
        output: output || undefined,
      };
    } catch (error) {
      return {
        success: false,
        // biome-ignore lint/nursery/noBaseToString: String() on unknown error is intentional
        error: error instanceof Error ? error.message : String(error),
        packageName: pkg,
        permission: perm,
        action,
      };
    }
  }
}
