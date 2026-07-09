/**
 * MCP Tool: adb_shell
 * Execute shell commands on Android device
 */

import { getAdbClient } from '../../adb/adbClient.js';
import type { McpTool } from '../McpTool.js';

const SH_C_WRAPPER_RE = /^sh\s+-c\s+([\s\S]+)$/i;
const POSIX_SINGLE_QUOTE_ESCAPE_RE = /'\\''/g;
const DOUBLE_QUOTE_ESCAPE_RE = /\\"/g;
const BACKSLASH_ESCAPE_RE = /\\\\/g;
const EMU_COMMAND_RE = /^emu\s+(.+)$/i;
const WHITESPACE_SPLIT_RE = /\s+/;

export interface ShellArgs {
  /** Shell command to execute on the device (e.g. "pm list packages"). */
  command: string;
  /** Optional package name for run-as execution context. */
  runAs?: string;
  /** Timeout in milliseconds (default: 30000). */
  timeoutMs?: number;
  /** Optional device serial when multiple devices are connected. */
  serial?: string;
}

/**
 * Normalizes a raw shell command by unwrapping `sh -c` wrappers and unescaping quotes.
 * @param rawCommand - The raw command string from the user.
 * @returns The normalized command string.
 */
function normalizeShellCommand(rawCommand: string): string {
  const trimmed = rawCommand.trim();
  // Detect `sh -c <payload>` wrapper and extract the inner command
  const shcMatch = trimmed.match(SH_C_WRAPPER_RE);
  if (!shcMatch) {
    return trimmed;
  }

  // Unwrap `sh -c "payload"` to get the raw command
  const payload = shcMatch[1].trim();
  if (!payload) {
    return '';
  }

  // If payload is quoted, unwrap one layer and unescape common quote escapes.
  if (
    (payload.startsWith("'") && payload.endsWith("'")) ||
    (payload.startsWith('"') && payload.endsWith('"'))
  ) {
    const quote = payload[0];
    let inner = payload.slice(1, -1);

    if (quote === "'") {
      // Unescape POSIX single-quote sequence '\''
      inner = inner.replace(POSIX_SINGLE_QUOTE_ESCAPE_RE, "'");
    } else {
      // Unescape double-quote and backslash escapes
      inner = inner.replace(DOUBLE_QUOTE_ESCAPE_RE, '"').replace(BACKSLASH_ESCAPE_RE, '\\');
    }

    return inner.trim();
  }

  // Handles malformed forms like: sh -c am start -n ...
  return payload;
}

/**
 * Implements the `adb_shell` MCP tool.
 * Executes arbitrary shell commands on the target Android device via ADB.
 */
export class ShellTool implements McpTool {
  readonly name = 'adb_shell';
  readonly description = `Execute a shell command on the connected Android device.

Common commands:
- pm list packages: List installed packages
- getprop ro.build.version.sdk: Get Android SDK version
- dumpsys battery: Get battery info
- wm size: Get screen resolution
- settings get system screen_brightness: Get screen brightness`;
  readonly inputSchema = {
    type: 'object' as const,
    properties: {
      command: {
        type: 'string',
        description: 'The shell command to execute',
      },
      runAs: {
        type: 'string',
        description: 'Optional package name to execute command via `run-as <package>` context',
      },
      timeoutMs: {
        type: 'number',
        description:
          'Optional timeout hint in milliseconds (best-effort, may not be supported by all shell commands)',
      },
      serial: {
        type: 'string',
        description: 'Optional device serial to target when multiple Android devices are connected',
      },
    },
    required: ['command'],
  };

  /**
   * MCP entry point — delegates to {@link executeShell}.
   * @param args - Raw arguments from the MCP client (validated against inputSchema).
   * @returns Tool result object with `success` boolean and data/error.
   */
  async execute(args: Record<string, unknown>): Promise<object> {
    return this.executeShell(args as unknown as ShellArgs);
  }

  /**
   * Executes the shell command on the connected device.
   * Handles command normalization, optional run-as context, and timeout.
   * @param args - Typed shell command arguments.
   * @returns `{ success, output, exitCode }` on success, `{ success: false, error }` on failure.
   */
  async executeShell(args: ShellArgs): Promise<object> {
    const adb = getAdbClient(args.serial);

    try {
      if (!args.command) {
        return {
          success: false,
          error: 'Command is required',
        };
      }

      const trimmedCommand = normalizeShellCommand(args.command);
      if (!trimmedCommand) {
        return {
          success: false,
          error: 'Command is empty after normalization',
        };
      }

      // Wrap in run-as context if a package name is provided
      const commandToRun = args.runAs
        ? `run-as ${args.runAs} sh -c ${JSON.stringify(trimmedCommand)}`
        : trimmedCommand;

      // Detect emulator console commands (emu <cmd>) and route via hostAdb emu channel
      const emuMatch = commandToRun.match(EMU_COMMAND_RE);

      const result = emuMatch
        ? await adb.hostAdb(
            ['emu', ...emuMatch[1].trim().split(WHITESPACE_SPLIT_RE).filter(Boolean)],
            {
              requireDevice: true,
            },
          )
        : await adb.shell(commandToRun);

      return {
        success: result.success,
        output: result.output,
        ...(result.success
          ? result.error
            ? { warning: result.error }
            : {}
          : { error: result.error }),
        serial: args.serial,
        normalizedCommand: trimmedCommand,
        ...(args.runAs ? { runAs: args.runAs } : {}),
        ...(typeof args.timeoutMs === 'number' ? { timeoutMsRequested: args.timeoutMs } : {}),
      };
    } catch (error: unknown) {
      const err = error as { message?: string };
      return {
        success: false,
        error: err.message || 'Shell command failed',
      };
    }
  }
}
