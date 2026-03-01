/**
 * MCP Tool: adb_shell
 * Execute shell commands on Android device
 */

import { getAdbClient } from '../../adb/adbClient.js';

export const shellTool = {
  name: 'adb_shell',
  description: `Execute a shell command on the connected Android device.

Common commands:
- pm list packages: List installed packages
- getprop ro.build.version.sdk: Get Android SDK version
- dumpsys battery: Get battery info
- wm size: Get screen resolution
- settings get system screen_brightness: Get screen brightness`,
  inputSchema: {
    type: 'object' as const,
    properties: {
      command: {
        type: 'string',
        description: 'The shell command to execute'
      }
    },
    required: ['command']
  }
};

export interface ShellArgs {
  command: string;
}

export async function executeShell(args: ShellArgs): Promise<object> {
  const adb = getAdbClient();
  
  try {
    if (!args.command) {
      return {
        success: false,
        error: 'Command is required'
      };
    }
    
    const result = await adb.shell(args.command);
    
    return {
      success: result.success,
      output: result.output,
      error: result.error
    };
  } catch (error: unknown) {
    const err = error as { message?: string };
    return {
      success: false,
      error: err.message || 'Shell command failed'
    };
  }
}
