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
      },
      runAs: {
        type: 'string',
        description: 'Optional package name to execute command via `run-as <package>` context'
      },
      timeoutMs: {
        type: 'number',
        description: 'Optional timeout hint in milliseconds (best-effort, may not be supported by all shell commands)'
      },
      serial: {
        type: 'string',
        description: 'Optional device serial to target when multiple Android devices are connected'
      }
    },
    required: ['command']
  }
};

export interface ShellArgs {
  command: string;
  runAs?: string;
  timeoutMs?: number;
  serial?: string;
}

function normalizeShellCommand(rawCommand: string): string {
  const trimmed = rawCommand.trim();
  const shcMatch = trimmed.match(/^sh\s+-c\s+([\s\S]+)$/i);
  if (!shcMatch) {
    return trimmed;
  }

  const payload = shcMatch[1].trim();
  if (!payload) {
    return '';
  }

  // If payload is quoted, unwrap one layer and unescape common quote escapes.
  if ((payload.startsWith("'") && payload.endsWith("'")) || (payload.startsWith('"') && payload.endsWith('"'))) {
    const quote = payload[0];
    let inner = payload.slice(1, -1);

    if (quote === "'") {
      inner = inner.replace(/'\\''/g, "'");
    } else {
      inner = inner.replace(/\\"/g, '"').replace(/\\\\/g, '\\');
    }

    return inner.trim();
  }

  // Handles malformed forms like: sh -c am start -n ...
  return payload;
}

export async function executeShell(args: ShellArgs): Promise<object> {
  const adb = getAdbClient(args.serial);
  
  try {
    if (!args.command) {
      return {
        success: false,
        error: 'Command is required'
      };
    }
    
    const trimmedCommand = normalizeShellCommand(args.command);
    if (!trimmedCommand) {
      return {
        success: false,
        error: 'Command is empty after normalization'
      };
    }

    const commandToRun = args.runAs
      ? `run-as ${args.runAs} sh -c ${JSON.stringify(trimmedCommand)}`
      : trimmedCommand;

    const emuMatch = commandToRun.match(/^emu\s+(.+)$/i);

    const result = emuMatch
      ? await adb.hostAdb(['emu', ...emuMatch[1].trim().split(/\s+/).filter(Boolean)], { requireDevice: true })
      : await adb.shell(commandToRun);
    
    return {
      success: result.success,
      output: result.output,
      ...(result.success
        ? (result.error ? { warning: result.error } : {})
        : { error: result.error }),
      serial: args.serial,
      normalizedCommand: trimmedCommand,
      ...(args.runAs ? { runAs: args.runAs } : {}),
      ...(typeof args.timeoutMs === 'number' ? { timeoutMsRequested: args.timeoutMs } : {})
    };
  } catch (error: unknown) {
    const err = error as { message?: string };
    return {
      success: false,
      error: err.message || 'Shell command failed'
    };
  }
}
