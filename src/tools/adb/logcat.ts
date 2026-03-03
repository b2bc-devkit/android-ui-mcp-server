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
- MyApp:D *:S - Only logs from MyApp at Debug level`,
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
  clear?: boolean;
  serial?: string;
}

export async function executeLogcat(args: LogcatArgs): Promise<object> {
  const adb = getAdbClient(args.serial);
  
  try {
    const result = await adb.logcat({
      lines: args.lines,
      filter: args.filter,
      clear: args.clear
    });
    
    if (args.clear) {
      return {
        success: true,
        message: 'Logcat buffer cleared'
      };
    }
    
    return {
      success: result.success,
      output: result.output,
      error: result.error,
      lineCount: result.output?.split('\n').length || 0,
      serial: args.serial
    };
  } catch (error: unknown) {
    const err = error as { message?: string };
    return {
      success: false,
      error: err.message || 'Logcat failed'
    };
  }
}
