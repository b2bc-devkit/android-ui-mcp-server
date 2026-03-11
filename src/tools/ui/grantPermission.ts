/**
 * MCP Tool: ui_grantPermission
 * Grant an Android runtime permission to an app via ADB shell pm grant.
 */

import { getAdbClient } from '../../adb/adbClient.js';

export const grantPermissionTool = {
  name: 'ui_grantPermission',
  description: `Grant an Android runtime permission to an installed app.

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

To revoke a permission use adb_setPermission with action: revoke.`,
  inputSchema: {
    type: 'object' as const,
    properties: {
      packageName: {
        type: 'string',
        description: 'Package name of the app, e.g. "com.example.myapp"'
      },
      permission: {
        type: 'string',
        description: 'Full permission name, e.g. "android.permission.CAMERA"'
      },
      serial: {
        type: 'string',
        description: 'Optional device serial when multiple devices are connected'
      }
    },
    required: ['packageName', 'permission']
  }
};

export interface GrantPermissionArgs {
  packageName: string;
  permission: string;
  serial?: string;
}

export async function executeGrantPermission(args: GrantPermissionArgs): Promise<object> {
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
        hint: 'Check that the app declares this permission in AndroidManifest.xml and that it is a runtime permission.'
      };
    }

    const output = (result.output || '').trim();
    const failed = /exception|error|failure|not a changeable permission/i.test(output);

    if (failed) {
      return {
        success: false,
        error: output || 'pm grant returned an error',
        packageName: pkg,
        permission: perm
      };
    }

    return {
      success: true,
      message: `Permission granted: ${perm} → ${pkg}`,
      packageName: pkg,
      permission: perm,
      output: output || undefined
    };
  } catch (error) {
    return {
      success: false,
      error: error instanceof Error ? error.message : String(error),
      packageName: pkg,
      permission: perm
    };
  }
}
