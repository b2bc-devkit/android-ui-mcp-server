/**
 * MCP Tool: adb_forwardPort
 * Manage ADB port forwarding: forward a local port on the host machine to a port or socket on the device.
 */

import { execa } from 'execa';
import { getAdbClient } from '../../adb/adbClient.js';
import type { McpTool } from '../McpTool.js';

const WHITESPACE_SPLIT_RE = /\s+/;

/**
 * Resolves the ADB executable path from the environment or falls back to the OS default.
 * @returns The ADB executable path string.
 */
function getAdbExecutable(): string {
  return process.env.ADB_EXECUTABLE?.trim() || (process.platform === 'win32' ? 'adb.exe' : 'adb');
}

export interface ForwardPortArgs {
  /** Forwarding action: 'add', 'remove', 'remove-all', or 'list'. */
  action: 'add' | 'remove' | 'remove-all' | 'list';
  /** Host-side TCP port (required for add/remove actions). */
  localPort?: number;
  /** Host-side local spec, e.g. "tcp:19999" or "localabstract:my_socket". */
  local?: string;
  /** Device-side TCP port to forward to (add action). */
  remotePort?: number;
  /** Device-side target, e.g. "tcp:8080" or "localabstract:my_socket". */
  remote?: string;
  /** Optional device serial when multiple devices are connected. */
  serial?: string;
}

/**
 * Implements the `adb_forwardPort` MCP tool.
 * Manages ADB port forwarding from a local host port to a port or socket on the device.
 */
export class ForwardPortTool implements McpTool {
  readonly name = 'adb_forwardPort';
  readonly description =
    `Manage ADB port forwarding: forward a local port on the host machine to a port or socket on the device.

Actions:
- add: Forward host tcp:<localPort> to device tcp:<remotePort> (or abstract:<socket>)
- remove: Remove forwarding for a specific local port
- remove-all: Remove all forwards
- list: List all active port forwards

Common use cases:
- Expose a device server (e.g. dev server, HTTP API) to localhost
- Forward a Chrome DevTools socket for inspection
- Create a tunnel for data transfer to/from the device

The device side can be tcp:<port>, localabstract:<name>, localreserved:<name>, or localfilesystem:<path>.`;
  readonly inputSchema = {
    type: 'object' as const,
    properties: {
      action: {
        type: 'string',
        enum: ['add', 'remove', 'remove-all', 'list'],
        description: 'Forwarding action to perform',
      },
      localPort: {
        type: 'number',
        description: 'Host-side TCP port (required for add/remove actions)',
      },
      local: {
        type: 'string',
        description:
          'Host-side local spec, e.g. "tcp:19999" or "localabstract:my_socket". Use this instead of localPort when you need a non-tcp or pre-formatted spec.',
      },
      remotePort: {
        type: 'number',
        description:
          'Device-side TCP port to forward to (add action). Shorthand for remote: "tcp:<port>". Prefer this over remote for simple TCP forwarding.',
      },
      remote: {
        type: 'string',
        description:
          'Device-side target, e.g. "tcp:8080", "localabstract:my_socket" (required for add if remotePort is not set)',
      },
      serial: {
        type: 'string',
        description: 'Optional device serial when multiple devices are connected',
      },
    },
    required: ['action'],
  };

  /**
   * MCP entry point — delegates to {@link executeForwardPort}.
   * @param args - Raw arguments from the MCP client (validated against inputSchema).
   * @returns Tool result object with `success` boolean and data/error.
   */
  async execute(args: Record<string, unknown>): Promise<object> {
    return this.executeForwardPort(args as unknown as ForwardPortArgs);
  }

  /**
   * Manages ADB port forwarding on the connected device.
   * Dispatches to add, remove, remove-all, or list based on the action argument.
   * @param args - Typed forward port arguments.
   * @returns Action-specific result object with `success` boolean.
   */
  // biome-ignore lint/complexity/noExcessiveCognitiveComplexity: port forwarding dispatcher with add/remove/list/remove-all actions
  async executeForwardPort(args: ForwardPortArgs): Promise<object> {
    const adb = getAdbExecutable();
    const effectiveSerial = args.serial ?? getAdbClient().getDeviceSerial();
    const serialArgs = effectiveSerial ? ['-s', effectiveSerial] : [];

    try {
      switch (args.action) {
        case 'list': {
          // biome-ignore lint/nursery/useAwaitThenable: execa returns a Promise
          const { stdout } = await execa(adb, [...serialArgs, 'forward', '--list'], {
            reject: false,
          });
          const forwards = (stdout || '')
            .split('\n')
            .map((l) => l.trim())
            .filter(Boolean)
            .map((line) => {
              const parts = line.split(WHITESPACE_SPLIT_RE);
              return { serial: parts[0], local: parts[1], remote: parts[2] };
            });
          return { success: true, forwards };
        }

        case 'add': {
          if (!args.localPort && !args.local) {
            return { success: false, error: 'localPort or local is required for add action' };
          }
          const remoteSpec =
            args.remote ?? (args.remotePort ? `tcp:${args.remotePort}` : undefined);
          if (!remoteSpec) {
            return {
              success: false,
              error:
                'remotePort or remote is required for add action (e.g. remotePort: 8080 or remote: "tcp:8080")',
            };
          }
          const localSpec = args.local ?? `tcp:${args.localPort}`;
          // biome-ignore lint/nursery/useAwaitThenable: execa returns a Promise
          const { exitCode, stderr } = await execa(
            adb,
            [...serialArgs, 'forward', localSpec, remoteSpec],
            { reject: false },
          );
          if (exitCode !== 0) {
            return { success: false, error: stderr || 'adb forward failed' };
          }
          return {
            success: true,
            message: `Forwarding ${localSpec} → ${remoteSpec}`,
            local: localSpec,
            remote: remoteSpec,
          };
        }

        case 'remove': {
          if (!args.localPort && !args.local) {
            return { success: false, error: 'localPort or local is required for remove action' };
          }
          const localSpec = args.local ?? `tcp:${args.localPort}`;
          // biome-ignore lint/nursery/useAwaitThenable: execa returns a Promise
          const { exitCode, stderr } = await execa(
            adb,
            [...serialArgs, 'forward', '--remove', localSpec],
            { reject: false },
          );
          if (exitCode !== 0) {
            return { success: false, error: stderr || 'adb forward --remove failed' };
          }
          return { success: true, message: `Forward removed: ${localSpec}` };
        }

        case 'remove-all': {
          // biome-ignore lint/nursery/useAwaitThenable: execa returns a Promise
          const { exitCode, stderr } = await execa(
            adb,
            [...serialArgs, 'forward', '--remove-all'],
            { reject: false },
          );
          if (exitCode !== 0) {
            return { success: false, error: stderr || 'adb forward --remove-all failed' };
          }
          return { success: true, message: 'All port forwards removed' };
        }

        default:
          return { success: false, error: `Unknown action: ${args.action}` };
      }
    } catch (error) {
      return {
        success: false,
        // biome-ignore lint/nursery/noBaseToString: String() on unknown error is intentional
        error: error instanceof Error ? error.message : String(error),
      };
    }
  }
}
