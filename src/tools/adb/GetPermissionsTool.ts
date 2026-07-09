/**
 * MCP Tool: adb_getPermissions
 * List all permissions declared and requested by a package.
 */

import { getAdbClient } from '../../adb/adbClient.js';
import type { McpTool } from '../McpTool.js';

const REQUESTED_PERMISSIONS_RE = /requested permissions:\n([\s\S]*?)(?:\n\s{4}\S|\n\s{2}\S|$)/;
const INSTALL_PERMISSIONS_RE = /install permissions:([\s\S]*?)(?:\n\s{4}\S|\n\s{2}\S|$)/;
const RUNTIME_PERMISSIONS_RE = /runtime permissions:([\s\S]*?)(?:\n\s{4}\S|\n\s{2}\S|$)/g;
const PERMISSION_GRANTED_RE = /^([\w.]+):\s*granted=(\w+)/;

export interface GetPermissionsArgs {
  /** Package name, e.g. "com.example.app". */
  packageName: string;
  /** Optional device serial when multiple devices are connected. */
  serial?: string;
}

interface PermissionEntry {
  /** Full permission name, e.g. "android.permission.CAMERA". */
  name: string;
  /** Whether the permission is currently granted. */
  granted: boolean;
  /** Permission protection level: dangerous, normal, signature, or unknown. */
  type: 'dangerous' | 'normal' | 'signature' | 'unknown';
}

/**
 * Classifies a permission name into a protection level based on known patterns.
 * @param name - The full permission name string.
 * @returns The classified type: 'dangerous', 'normal', 'signature', or 'unknown'.
 */
function classifyType(name: string): 'dangerous' | 'normal' | 'signature' | 'unknown' {
  // Well-known dangerous permission groups
  const dangerousPatterns = [
    'READ_CONTACTS',
    'WRITE_CONTACTS',
    'READ_CALL_LOG',
    'WRITE_CALL_LOG',
    'READ_PHONE_STATE',
    'CALL_PHONE',
    'ADD_VOICEMAIL',
    'USE_SIP',
    'CAMERA',
    'RECORD_AUDIO',
    'READ_CALENDAR',
    'WRITE_CALENDAR',
    'READ_SMS',
    'RECEIVE_SMS',
    'SEND_SMS',
    'RECEIVE_MMS',
    'READ_EXTERNAL_STORAGE',
    'WRITE_EXTERNAL_STORAGE',
    'ACCESS_FINE_LOCATION',
    'ACCESS_COARSE_LOCATION',
    'ACCESS_BACKGROUND_LOCATION',
    'BODY_SENSORS',
    'ACTIVITY_RECOGNITION',
    'GET_ACCOUNTS',
    'READ_MEDIA_IMAGES',
    'READ_MEDIA_VIDEO',
    'READ_MEDIA_AUDIO',
    'POST_NOTIFICATIONS',
    'BLUETOOTH_SCAN',
    'BLUETOOTH_CONNECT',
    'BLUETOOTH_ADVERTISE',
    'UWB_RANGING',
    'NEARBY_WIFI_DEVICES',
    'MANAGE_WIFI_INTERFACES',
    'REQUEST_INSTALL_PACKAGES',
    'SYSTEM_ALERT_WINDOW',
    'MANAGE_EXTERNAL_STORAGE',
  ];
  const normalPatterns = [
    'INTERNET',
    'ACCESS_NETWORK_STATE',
    'ACCESS_WIFI_STATE',
    'CHANGE_NETWORK_STATE',
    'CHANGE_WIFI_STATE',
    'CHANGE_WIFI_MULTICAST_STATE',
    'BLUETOOTH',
    'BLUETOOTH_ADMIN',
    'NFC',
    'FLASHLIGHT',
    'VIBRATE',
    'WAKE_LOCK',
    'RECEIVE_BOOT_COMPLETED',
    'FOREGROUND_SERVICE',
    'FOREGROUND_SERVICE_CAMERA',
    'FOREGROUND_SERVICE_LOCATION',
    'FOREGROUND_SERVICE_MEDIA_PLAYBACK',
    'USE_BIOMETRIC',
    'USE_FINGERPRINT',
    'SET_ALARM',
    'SET_WALLPAPER',
    'SET_WALLPAPER_HINTS',
    'BILLING',
    'AD_ID',
  ];

  const simpleName = name.split('.').pop() || name;
  if (dangerousPatterns.some((p) => simpleName === p)) return 'dangerous';
  if (normalPatterns.some((p) => simpleName === p)) return 'normal';
  if (name.startsWith('android.') || name.startsWith('com.android.')) {
    return 'normal';
  }
  return 'unknown';
}

/**
 * Implements the `adb_getPermissions` MCP tool.
 * Lists all permissions declared and requested by a package, with grant status and type.
 */
export class GetPermissionsTool implements McpTool {
  readonly name = 'adb_getPermissions';
  readonly description =
    'List all permissions declared and requested by a package, including their grant status (granted/denied) and type (dangerous/normal/signature). Useful for debugging permission-related issues without reading logcat noise.';
  readonly inputSchema = {
    type: 'object' as const,
    properties: {
      packageName: {
        type: 'string',
        description: 'Package name, e.g. com.example.app',
      },
      serial: {
        type: 'string',
        description: 'Device serial number (optional, uses first device if omitted)',
      },
    },
    required: ['packageName'],
  };

  /**
   * MCP entry point — delegates to {@link executeGetPermissions}.
   * @param args - Raw arguments from the MCP client (validated against inputSchema).
   * @returns Tool result object with `success` boolean and data/error.
   */
  async execute(args: Record<string, unknown>): Promise<object> {
    return this.executeGetPermissions(args as unknown as GetPermissionsArgs);
  }

  /**
   * Retrieves all permissions for the specified package from the connected device.
   * Parses pm dump output for requested, install, and runtime permission sections.
   * @param args - Typed get permissions arguments.
   * @returns `{ success, packageName, summary, permissions }` on success, `{ success: false, error }` on failure.
   */
  // biome-ignore lint/complexity/noExcessiveCognitiveComplexity: pm dump parser extracting requested/install/runtime permission sections
  async executeGetPermissions(args: GetPermissionsArgs): Promise<object> {
    const adb = getAdbClient(args.serial);

    try {
      // pm dump gives us the most complete picture of both declared + granted status
      const result = await adb.shell(`pm dump ${args.packageName} 2>&1`);

      if (!result.success || !result.output) {
        return {
          success: false,
          error: result.error || 'pm dump failed',
          packageName: args.packageName,
        };
      }

      const output = result.output;

      // Check for package not found
      if (output.includes('Unable to find package') || output.includes('Unknown package')) {
        return {
          success: false,
          error: `Package '${args.packageName}' not found on device`,
          packageName: args.packageName,
        };
      }

      const permissions: PermissionEntry[] = [];
      const seen = new Set<string>();

      // Parse "requested permissions:" section — lists all permissions the app declared in manifest
      const requestedMatch = output.match(REQUESTED_PERMISSIONS_RE);
      const requestedPerms = new Set<string>();
      if (requestedMatch) {
        for (const line of requestedMatch[1].split('\n')) {
          const perm = line.trim();
          if (perm?.includes('.')) {
            requestedPerms.add(perm);
          }
        }
      }

      // Parse "install permissions:" — permissions granted at install time (non-dangerous)
      const installMatch = output.match(INSTALL_PERMISSIONS_RE);
      if (installMatch) {
        for (const line of installMatch[1].split('\n')) {
          const trimmed = line.trim();
          const m = trimmed.match(PERMISSION_GRANTED_RE);
          if (m) {
            const name = m[1];
            const granted = m[2] === 'true';
            if (!seen.has(name)) {
              seen.add(name);
              permissions.push({ name, granted, type: classifyType(name) });
            }
          }
        }
      }

      // Parse "runtime permissions:" sections (per userId) — dangerous permissions
      const runtimeSections = output.matchAll(RUNTIME_PERMISSIONS_RE);
      for (const section of runtimeSections) {
        for (const line of section[1].split('\n')) {
          const trimmed = line.trim();
          const m = trimmed.match(PERMISSION_GRANTED_RE);
          if (m) {
            const name = m[1];
            const granted = m[2] === 'true';
            if (!seen.has(name)) {
              seen.add(name);
              permissions.push({ name, granted, type: 'dangerous' });
            } else {
              // Update grant status if we already have it (runtime overrides install)
              const existing = permissions.find((p) => p.name === name);
              if (existing) {
                existing.granted = granted;
                existing.type = 'dangerous';
              }
            }
          }
        }
      }

      // Add requested permissions that weren't found in install/runtime sections (typically denied dangerous ones)
      for (const perm of requestedPerms) {
        if (!seen.has(perm)) {
          seen.add(perm);
          permissions.push({ name: perm, granted: false, type: classifyType(perm) });
        }
      }

      // Sort: dangerous first, then by granted desc, then alphabetically
      permissions.sort((a, b) => {
        const typeOrder = { dangerous: 0, normal: 1, signature: 2, unknown: 3 };
        const tDiff = typeOrder[a.type] - typeOrder[b.type];
        if (tDiff !== 0) return tDiff;
        if (a.granted !== b.granted) return a.granted ? -1 : 1;
        return a.name.localeCompare(b.name);
      });

      const granted = permissions.filter((p) => p.granted);
      const denied = permissions.filter((p) => !p.granted);
      const dangerous = permissions.filter((p) => p.type === 'dangerous');

      return {
        success: true,
        packageName: args.packageName,
        serial: args.serial,
        summary: {
          total: permissions.length,
          granted: granted.length,
          denied: denied.length,
          dangerous: dangerous.length,
          dangerousGranted: dangerous.filter((p) => p.granted).length,
          dangerousDenied: dangerous.filter((p) => !p.granted).length,
        },
        permissions,
      };
    } catch (error: unknown) {
      const err = error as { message?: string };
      return {
        success: false,
        error: err.message || 'Failed to retrieve permissions',
        packageName: args.packageName,
      };
    }
  }
}
