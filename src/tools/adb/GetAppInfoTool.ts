/**
 * MCP Tool: adb_getAppInfo
 * Get detailed information about an installed Android app.
 */

import { getAdbClient } from '../../adb/adbClient.js';
import type { McpTool } from '../McpTool.js';

const DECLARED_PERMISSIONS_RE = /declared permissions:([\s\S]*?)(?=\npackage|\nUser \d|$)/i;
const PACKAGE_NAME_FORMAT_RE = /^[a-zA-Z][a-zA-Z0-9._]*$/;
const VERSION_NAME_RE = /versionName=([^\s\n]+)/;
const VERSION_CODE_RE = /versionCode=(\d+)/;
const DATA_DIR_RE = /dataDir=([^\s\n]+)/;
const FIRST_INSTALL_TIME_RE = /firstInstallTime=([^\n]+)/;
const LAST_UPDATE_TIME_RE = /lastUpdateTime=([^\n]+)/;
const TARGET_SDK_RE = /targetSdk=(\d+)/;
const MIN_SDK_RE = /minSdk=(\d+)/;
const PACKAGE_PATH_RE = /package:(.+)/;

export interface GetAppInfoArgs {
  /** App package name, e.g. "com.example.myapp". */
  packageName: string;
  /** Optional device serial when multiple devices are connected. */
  serial?: string;
}

/**
 * Extracts a single field from dumpsys output using a regex pattern.
 * @param output - The raw dumpsys output string.
 * @param pattern - Regex with one capture group for the field value.
 * @returns The trimmed matched value, or empty string if not found.
 */
function extractField(output: string, pattern: RegExp): string {
  const m = output.match(pattern);
  return m ? m[1].trim() : '';
}

/**
 * Extracts declared permission names from the dumpsys package output.
 * @param output - The raw dumpsys output string.
 * @returns Array of permission name strings.
 */
function extractPermissions(output: string): string[] {
  const section = output.match(DECLARED_PERMISSIONS_RE);
  if (!section) return [];
  const lines = section[1].split('\n');
  return lines
    .map((l) => l.trim())
    .filter((l) => l.startsWith('android.permission.') || l.includes('.permission.'))
    .map((l) => l.split(':')[0].trim());
}

/**
 * Implements the `adb_getAppInfo` MCP tool.
 * Retrieves detailed information about an installed Android app via dumpsys and pm path.
 */
export class GetAppInfoTool implements McpTool {
  readonly name = 'adb_getAppInfo';
  readonly description = `Get detailed information about an installed Android app.

Returns version name, version code, install path, data directory, and declared permissions.
Uses "adb shell dumpsys package" and "adb shell pm path" under the hood.`;
  readonly inputSchema = {
    type: 'object' as const,
    properties: {
      packageName: {
        type: 'string',
        description: 'App package name, e.g. "com.example.myapp"',
      },
      serial: {
        type: 'string',
        description: 'Optional device serial when multiple devices are connected',
      },
    },
    required: ['packageName'],
  };

  /**
   * MCP entry point — delegates to {@link executeGetAppInfo}.
   * @param args - Raw arguments from the MCP client (validated against inputSchema).
   * @returns Tool result object with `success` boolean and data/error.
   */
  async execute(args: Record<string, unknown>): Promise<object> {
    return this.executeGetAppInfo(args as unknown as GetAppInfoArgs);
  }

  /**
   * Retrieves detailed app information from the connected device.
   * Runs dumpsys package and pm path in parallel, then parses version, paths, and permissions.
   * @param args - Typed get app info arguments.
   * @returns `{ success, packageName, versionName, ... }` on success, `{ success: false, error }` on failure.
   */
  async executeGetAppInfo(args: GetAppInfoArgs): Promise<object> {
    const adb = getAdbClient(args.serial);

    // Validate package name to prevent injection
    if (!PACKAGE_NAME_FORMAT_RE.test(args.packageName)) {
      return {
        success: false,
        error: 'Invalid package name format',
        errorCode: 'INVALID_PACKAGE_NAME',
      };
    }

    try {
      // Run dumpsys and pm path in parallel for efficiency
      const [dumpsysResult, pathResult] = await Promise.all([
        adb.shell(`dumpsys package ${args.packageName}`),
        adb.shell(`pm path ${args.packageName}`),
      ]);

      if (!dumpsysResult.success) {
        return {
          success: false,
          error: dumpsysResult.error || 'Failed to run dumpsys',
          errorCode: 'SHELL_ERROR',
        };
      }

      const output = dumpsysResult.output || '';

      // Check if package exists
      if (output.includes('Unable to find package') || !output.includes('Package [')) {
        return {
          success: false,
          error: `Package not found: ${args.packageName}`,
          errorCode: 'PACKAGE_NOT_FOUND',
          suggestion: 'Run adb_shell with "pm list packages" to see installed packages',
        };
      }

      const versionName = extractField(output, VERSION_NAME_RE);
      const versionCode = extractField(output, VERSION_CODE_RE);
      const dataDir = extractField(output, DATA_DIR_RE);
      const firstInstallTime = extractField(output, FIRST_INSTALL_TIME_RE);
      const lastUpdateTime = extractField(output, LAST_UPDATE_TIME_RE);
      const targetSdk = extractField(output, TARGET_SDK_RE);
      const minSdk = extractField(output, MIN_SDK_RE);

      // Extract install path
      let installPath = '';
      if (pathResult.success && pathResult.output) {
        const pathMatch = pathResult.output.match(PACKAGE_PATH_RE);
        if (pathMatch) installPath = pathMatch[1].trim();
      }

      const permissions = extractPermissions(output);

      // Extract activity names matching *Activity* pattern from the dumpsys output
      const activityMatches = [...output.matchAll(/\s+([\w.]+Activity\w*)\s+filter/g)];
      const activities = [...new Set(activityMatches.map((m) => m[1]))].slice(0, 20);

      return {
        success: true,
        packageName: args.packageName,
        versionName,
        versionCode,
        installPath,
        dataDir,
        firstInstallTime,
        lastUpdateTime,
        targetSdk: targetSdk ? parseInt(targetSdk, 10) : undefined,
        minSdk: minSdk ? parseInt(minSdk, 10) : undefined,
        activities,
        permissions,
      };
    } catch (error) {
      return {
        success: false,
        // biome-ignore lint/nursery/noBaseToString: String() on unknown error is intentional
        error: error instanceof Error ? error.message : String(error),
        errorCode: 'UNEXPECTED_ERROR',
      };
    }
  }
}
