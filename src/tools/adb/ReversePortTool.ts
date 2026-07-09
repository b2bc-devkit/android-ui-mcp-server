/**
 * MCP Tool: adb_reversePort
 * Manage ADB reverse port forwarding: forward a port on the device to a port on the host machine.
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

export interface ReversePortArgs {
  /** Reverse forwarding action: 'add', 'remove', 'remove-all', or 'list'. */
  action: 'add' | 'remove' | 'remove-all' | 'list';
  /** Device-side TCP port (required for add/remove actions). */
  remotePort?: number;
  /** Host-side TCP port to forward to (required for add). */
  localPort?: number;
  /** Optional device serial when multiple devices are connected. */
  serial?: string;
}

/**
 * Implements the `adb_reversePort` MCP tool.
 * Manages ADB reverse port forwarding from a device port to a host machine port.
 */
export class ReversePortTool implements McpTool {
  readonly name = 'adb_reversePort';
  readonly description =
    `Manage ADB reverse port forwarding: forward a port on the device to a port on the host machine.

Actions:
- add: Reverse-forward device tcp:<remotePort> to host tcp:<localPort>
- remove: Remove a specific reverse forward from the device
- remove-all: Remove all reverse forwards
- list: List all active reverse forwards

Common use cases:
- Let an Android app reach a service running on your laptop (e.g. local dev server)
- Expose a host WebSocket server to the device without Wi-Fi configuration
- Tunnel Metro bundler or backend APIs to the app during development

Example: action=add remotePort=3000 localPort=3000  → device:tcp:3000 → host:tcp:3000`;
  readonly inputSchema = {
    type: 'object' as const,
    properties: {
      action: {
        type: 'string',
        enum: ['add', 'remove', 'remove-all', 'list'],
        description: 'Reverse forwarding action to perform',
      },
      remotePort: {
        type: 'number',
        description: 'Device-side TCP port (required for add/remove actions)',
      },
      localPort: {
        type: 'number',
        description: 'Host-side TCP port to forward to (required for add)',
      },
      serial: {
        type: 'string',
        description: 'Optional device serial when multiple devices are connected',
      },
    },
    required: ['action'],
  };

  /**
   * MCP entry point — delegates to {@link executeReversePort}.
   * @param args - Raw arguments from the MCP client (validated against inputSchema).
   * @returns Tool result object with `success` boolean and data/error.
   */
  async execute(args: Record<string, unknown>): Promise<object> {
    return this.executeReversePort(args as unknown as ReversePortArgs);
  }

  /**
   * Manages ADB reverse port forwarding on the connected device.
   * Dispatches to add, remove, remove-all, or list based on the action argument.
   * @param args - Typed reverse port arguments.
   * @returns Action-specific result object with `success` boolean.
   */
  async executeReversePort(args: ReversePortArgs): Promise<object> {
    const adb = getAdbExecutable();
    const effectiveSerial = args.serial ?? getAdbClient().getDeviceSerial();
    const serialArgs = effectiveSerial ? ['-s', effectiveSerial] : [];

    try {
      switch (args.action) {
        case 'list': {
          // biome-ignore lint/nursery/useAwaitThenable: execa returns a Promise
          const { stdout } = await execa(adb, [...serialArgs, 'reverse', '--list'], {
            reject: false,
          });
          const reverses = (stdout || '')
            .split('\n')
            .map((l) => l.trim())
            .filter(Boolean)
            .map((line) => {
              const parts = line.split(WHITESPACE_SPLIT_RE);
              return { serial: parts[0], remote: parts[1], local: parts[2] };
            });
          return { success: true, reverses };
        }

        case 'add': {
          if (!args.remotePort) {
            return { success: false, error: 'remotePort is required for add action' };
          }
          if (!args.localPort) {
            return { success: false, error: 'localPort is required for add action' };
          }
          const remoteSpec = `tcp:${args.remotePort}`;
          const localSpec = `tcp:${args.localPort}`;
          // biome-ignore lint/nursery/useAwaitThenable: execa returns a Promise
          const { exitCode, stderr } = await execa(
            adb,
            [...serialArgs, 'reverse', remoteSpec, localSpec],
            { reject: false },
          );
          if (exitCode !== 0) {
            return { success: false, error: stderr || 'adb reverse failed' };
          }
          return {
            success: true,
            message: `Reverse forwarding device:${remoteSpec} → host:${localSpec}`,
            remote: remoteSpec,
            local: localSpec,
          };
        }

        case 'remove': {
          if (!args.remotePort) {
            return { success: false, error: 'remotePort is required for remove action' };
          }
          // biome-ignore lint/nursery/useAwaitThenable: execa returns a Promise
          const { exitCode, stderr } = await execa(
            adb,
            [...serialArgs, 'reverse', '--remove', `tcp:${args.remotePort}`],
            { reject: false },
          );
          if (exitCode !== 0) {
            return { success: false, error: stderr || 'adb reverse --remove failed' };
          }
          return { success: true, message: `Reverse forward removed: tcp:${args.remotePort}` };
        }

        case 'remove-all': {
          // biome-ignore lint/nursery/useAwaitThenable: execa returns a Promise
          const { exitCode, stderr } = await execa(
            adb,
            [...serialArgs, 'reverse', '--remove-all'],
            { reject: false },
          );
          if (exitCode !== 0) {
            return { success: false, error: stderr || 'adb reverse --remove-all failed' };
          }
          return { success: true, message: 'All reverse port forwards removed' };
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
