/**
 * MCP Tool: adb_run_as_shell
 * Execute shell command as app UID via run-as
 */

import { getAdbClient } from '../../adb/adbClient.js';
import type { McpTool } from '../McpTool.js';

const SHELL_SINGLE_QUOTE_RE = /'/g;
const PACKAGE_NAME_RE = /^[a-zA-Z0-9_]+(\.[a-zA-Z0-9_]+)+$/;

export interface RunAsShellArgs {
  /** Android package name used by run-as (e.g. "com.example.app"). */
  packageName: string;
  /** Shell command to execute under the run-as context. */
  command: string;
  /** Optional device serial to target when multiple Android devices are connected. */
  serial?: string;
}

/**
 * Safely single-quote a string for POSIX shell usage.
 * @param value - The string to quote.
 * @returns The shell-safe single-quoted string.
 */
function shellSingleQuote(value: string): string {
  // Safe single-quote escaping for POSIX shell: ' -> '\''
  return `'${value.replace(SHELL_SINGLE_QUOTE_RE, `'\\''`)}'`;
}

/**
 * Checks whether a string looks like a valid Android package name.
 * @param value - The string to validate.
 * @returns True if the value matches the package name pattern.
 */
function isLikelyPackageName(value: string): boolean {
  return PACKAGE_NAME_RE.test(value);
}

/**
 * Implements the `adb_run_as_shell` MCP tool.
 * Executes a shell command on the device using Android run-as (application UID context).
 */
export class RunAsShellTool implements McpTool {
  readonly name = 'adb_run_as_shell';
  readonly description =
    `Execute a shell command on the device using Android run-as (application UID context).

This is useful for reading app-private files or running app-bundled binaries, e.g.:
run-as com.example.app /data/user/0/com.example.app/files/bin/tool --help

Requirements:
- The target app package must be installed
- App must be debuggable (run-as supported)
- Command runs inside device shell, so redirections/pipes are supported`;
  readonly inputSchema = {
    type: 'object' as const,
    properties: {
      packageName: {
        type: 'string',
        description: 'Android package name used by run-as (e.g., com.mparted)',
      },
      command: {
        type: 'string',
        description: 'Shell command to execute under run-as context',
      },
      serial: {
        type: 'string',
        description: 'Optional device serial to target when multiple Android devices are connected',
      },
    },
    required: ['packageName', 'command'],
  };

  /**
   * MCP entry point — delegates to {@link executeRunAsShell}.
   * @param args - Raw arguments from the MCP client (validated against inputSchema).
   * @returns Tool result object with `success` boolean and data/error.
   */
  async execute(args: Record<string, unknown>): Promise<object> {
    return this.executeRunAsShell(args as unknown as RunAsShellArgs);
  }

  /**
   * Executes a shell command under run-as context on the connected device.
   * Validates the package name format and wraps the command in single quotes.
   * @param args - Typed run-as shell arguments.
   * @returns `{ success, output, executed, ... }` on success, `{ success: false, error }` on failure.
   */
  async executeRunAsShell(args: RunAsShellArgs): Promise<object> {
    const adb = getAdbClient(args.serial);

    try {
      if (!args.packageName) {
        return {
          success: false,
          error: 'packageName is required',
        };
      }

      if (!isLikelyPackageName(args.packageName)) {
        return {
          success: false,
          error: `Invalid packageName format: ${args.packageName}`,
        };
      }

      if (!args.command) {
        return {
          success: false,
          error: 'command is required',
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
        executed: wrapped,
      };
    } catch (error: unknown) {
      const err = error as { message?: string };
      return {
        success: false,
        error: err.message || 'run-as shell command failed',
        packageName: args.packageName,
        serial: args.serial,
      };
    }
  }
}
