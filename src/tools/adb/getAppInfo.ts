/**
 * MCP Tool: adb_getAppInfo
 * Get detailed information about an installed Android app.
 */

import { getAdbClient } from '../../adb/adbClient.js';

export const getAppInfoTool = {
  name: 'adb_getAppInfo',
  description: `Get detailed information about an installed Android app.

Returns version name, version code, install path, data directory, and declared permissions.
Uses "adb shell dumpsys package" and "adb shell pm path" under the hood.`,
  inputSchema: {
    type: 'object' as const,
    properties: {
      packageName: {
        type: 'string',
        description: 'App package name, e.g. "com.example.myapp"'
      },
      serial: {
        type: 'string',
        description: 'Optional device serial when multiple devices are connected'
      }
    },
    required: ['packageName']
  }
};

export interface GetAppInfoArgs {
  packageName: string;
  serial?: string;
}

function extractField(output: string, pattern: RegExp): string {
  const m = output.match(pattern);
  return m ? m[1].trim() : '';
}

function extractPermissions(output: string): string[] {
  const section = output.match(/declared permissions:([\s\S]*?)(?=\npackage|\nUser \d|$)/i);
  if (!section) return [];
  const lines = section[1].split('\n');
  return lines
    .map(l => l.trim())
    .filter(l => l.startsWith('android.permission.') || l.includes('.permission.'))
    .map(l => l.split(':')[0].trim());
}

export async function executeGetAppInfo(args: GetAppInfoArgs): Promise<object> {
  const adb = getAdbClient(args.serial);

  // Validate package name to prevent injection
  if (!/^[a-zA-Z][a-zA-Z0-9._]*$/.test(args.packageName)) {
    return {
      success: false,
      error: 'Invalid package name format',
      errorCode: 'INVALID_PACKAGE_NAME'
    };
  }

  try {
    const [dumpsysResult, pathResult] = await Promise.all([
      adb.shell(`dumpsys package ${args.packageName}`),
      adb.shell(`pm path ${args.packageName}`)
    ]);

    if (!dumpsysResult.success) {
      return {
        success: false,
        error: dumpsysResult.error || 'Failed to run dumpsys',
        errorCode: 'SHELL_ERROR'
      };
    }

    const output = dumpsysResult.output || '';

    // Check if package exists
    if (output.includes('Unable to find package') || !output.includes('Package [')) {
      return {
        success: false,
        error: `Package not found: ${args.packageName}`,
        errorCode: 'PACKAGE_NOT_FOUND',
        suggestion: 'Run adb_shell with "pm list packages" to see installed packages'
      };
    }

    const versionName = extractField(output, /versionName=([^\s\n]+)/);
    const versionCode = extractField(output, /versionCode=(\d+)/);
    const dataDir = extractField(output, /dataDir=([^\s\n]+)/);
    const firstInstallTime = extractField(output, /firstInstallTime=([^\n]+)/);
    const lastUpdateTime = extractField(output, /lastUpdateTime=([^\n]+)/);
    const targetSdk = extractField(output, /targetSdk=(\d+)/);
    const minSdk = extractField(output, /minSdk=(\d+)/);

    // Extract install path
    let installPath = '';
    if (pathResult.success && pathResult.output) {
      const pathMatch = pathResult.output.match(/package:(.+)/);
      if (pathMatch) installPath = pathMatch[1].trim();
    }

    const permissions = extractPermissions(output);

    // Extract activities
    const activityMatches = [...output.matchAll(/\s+([\w.]+Activity\w*)\s+filter/g)];
    const activities = [...new Set(activityMatches.map(m => m[1]))].slice(0, 20);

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
      permissions
    };
  } catch (error) {
    return {
      success: false,
      error: error instanceof Error ? error.message : String(error),
      errorCode: 'UNEXPECTED_ERROR'
    };
  }
}
