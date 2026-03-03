/**
 * MCP Tool: adb_run_as_shell
 * Execute shell command as app UID via run-as
 */

import { getAdbClient } from '../../adb/adbClient.js';

export const runAsShellTool = {
  name: 'adb_run_as_shell',
  description: `Execute a shell command on the device using Android run-as (application UID context).

This is useful for reading app-private files or running app-bundled binaries, e.g.:
run-as com.example.app /data/user/0/com.example.app/files/bin/tool --help

Requirements:
- The target app package must be installed
- App must be debuggable (run-as supported)
- Command runs inside device shell, so redirections/pipes are supported`,
  inputSchema: {
    type: 'object' as const,
    properties: {
      packageName: {
        type: 'string',
        description: 'Android package name used by run-as (e.g., com.mparted)'
      },
      command: {
        type: 'string',
        description: 'Shell command to execute under run-as context'
      },
      serial: {
        type: 'string',
        description: 'Optional device serial to target when multiple Android devices are connected'
      }
    },
    required: ['packageName', 'command']
  }
};

export interface RunAsShellArgs {
  packageName: string;
  command: string;
  serial?: string;
}

function shellSingleQuote(value: string): string {
  // Safe single-quote escaping for POSIX shell: ' -> '\''
  return `'${value.replace(/'/g, `'\\''`)}'`;
}

function isLikelyPackageName(value: string): boolean {
  return /^[a-zA-Z0-9_]+(\.[a-zA-Z0-9_]+)+$/.test(value);
}

export async function executeRunAsShell(args: RunAsShellArgs): Promise<object> {
  const adb = getAdbClient(args.serial);

  try {
    if (!args.packageName) {
      return {
        success: false,
        error: 'packageName is required'
      };
    }

    if (!isLikelyPackageName(args.packageName)) {
      return {
        success: false,
        error: `Invalid packageName format: ${args.packageName}`
      };
    }

    if (!args.command) {
      return {
        success: false,
        error: 'command is required'
      };
    }

    const wrapped = `run-as ${args.packageName} sh -c ${shellSingleQuote(args.command)}`;
    const result = await adb.shell(wrapped);

    return {
      success: result.success,
      output: result.output,
      error: result.error,
      packageName: args.packageName,
      serial: args.serial,
      executed: wrapped
    };
  } catch (error: unknown) {
    const err = error as { message?: string };
    return {
      success: false,
      error: err.message || 'run-as shell command failed',
      packageName: args.packageName,
      serial: args.serial
    };
  }
}
