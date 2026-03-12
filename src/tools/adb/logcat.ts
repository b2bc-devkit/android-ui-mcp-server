/**
 * MCP Tool: adb_logcat
 * View Android device logs
 */

import { getAdbClient } from '../../adb/adbClient.js';

export const logcatTool = {
  name: 'adb_logcat',
  description: `View logs from the connected Android device.

Filter examples:
- *:E - Only errors
- *:W - Warnings and above
- ActivityManager:I *:S - Only ActivityManager at Info level
- MyApp:D *:S - Only logs from MyApp at Debug level

Use packageName + strict:true to see ONLY logs from a specific app process (filtered by PID).`,
  inputSchema: {
    type: 'object' as const,
    properties: {
      lines: {
        type: 'number',
        description: 'Number of recent log lines to retrieve (default: 100)',
        default: 100
      },
      filter: {
        type: 'string',
        description: 'Logcat filter spec (e.g., "*:E" for errors only)'
      },
      packageName: {
        type: 'string',
        description: 'Package name of the app to filter logs for (e.g., "com.example.app"). When provided with strict:true, only logs from the app\'s PID are returned.'
      },
      strict: {
        type: 'boolean',
        description: 'When true and packageName is provided, filter logcat output exclusively by the app\'s PID. No logs from other processes will be included. (default: false)',
        default: false
      },
      clear: {
        type: 'boolean',
        description: 'Clear the logcat buffer instead of reading',
        default: false
      },
      serial: {
        type: 'string',
        description: 'Optional device serial to target when multiple Android devices are connected'
      }
    },
    required: []
  }
};

export interface LogcatArgs {
  lines?: number;
  filter?: string;
  packageName?: string;
  strict?: boolean;
  clear?: boolean;
  serial?: string;
}

export async function executeLogcat(args: LogcatArgs): Promise<object> {
  const adb = getAdbClient(args.serial);
  
  try {
    if (args.clear) {
      await adb.logcat({ clear: true });
      return {
        success: true,
        message: 'Logcat buffer cleared'
      };
    }

    const lineLimit = args.lines ?? 100;

    // Validate and normalise the filter string.
    // Valid logcat filter tokens are:  TAG:LEVEL  or  *:LEVEL
    // where LEVEL ∈ {V, D, I, W, E, F, S} (case-insensitive).
    const VALID_FILTER_TOKEN = /^[A-Za-z0-9_.*]+:[VDIWEFSvdiwefs]$/;
    let filterHint: string | undefined;

    const buildFilter = (f: string | undefined): string => {
      if (!f) return '';

      // Warn when a bare token (no ":LEVEL") is present — likely a mistake.
      const tokens = f.trim().split(/\s+/);
      const bareTokens = tokens.filter(t => !t.includes(':'));
      if (bareTokens.length > 0) {
        filterHint = `Filter token(s) without a log level: ${bareTokens.join(', ')}. ` +
          'Expected format is TAG:LEVEL (e.g. "MyApp:D"). ' +
          'Bare tokens are passed through but may not filter as expected.';
      }

      const effective = (f.includes('*:') ? f : `${f} *:S`).trim();
      return ` ${effective}`;
    };

    // Strict PID filtering: resolve the app's PID and use --pid= logcat flag
    if (args.strict && args.packageName) {
      const pidResult = await adb.shell(`pidof ${args.packageName}`);
      if (!pidResult.success || !pidResult.output?.trim()) {
        return {
          success: false,
          error: `Could not resolve PID for package '${args.packageName}'. Is the app running?`,
          packageName: args.packageName,
          serial: args.serial
        };
      }
      const pid = pidResult.output.trim().split(/\s+/)[0];
      const filterPart = buildFilter(args.filter);
      const result = await adb.shell(`logcat -d -t ${lineLimit} --pid=${pid}${filterPart}`);
      return {
        success: result.success,
        output: result.output,
        error: result.error,
        lineCount: result.output?.split('\n').length || 0,
        packageName: args.packageName,
        pid,
        serial: args.serial,
        ...(filterHint ? { filterHint } : {})
      };
    }

    const result = await adb.logcat({
      lines: lineLimit,
      filter: args.filter ? (args.filter.includes('*:') ? args.filter : `${args.filter} *:S`) : undefined,
    });
    
    return {
      success: result.success,
      output: result.output,
      error: result.error,
      lineCount: result.output?.split('\n').length || 0,
      serial: args.serial,
      ...(filterHint ? { filterHint } : {})
    };
  } catch (error: unknown) {
    const err = error as { message?: string };
    return {
      success: false,
      error: err.message || 'Logcat failed'
    };
  }
}
