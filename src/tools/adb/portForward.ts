/**
 * MCP Tools: adb_forwardPort / adb_reversePort
 * Manage ADB port forwarding and reverse tunnels.
 */

import { execa } from 'execa';
import { getAdbClient } from '../../adb/adbClient.js';

function getAdbExecutable(): string {
  return process.env.ADB_EXECUTABLE?.trim() || (process.platform === 'win32' ? 'adb.exe' : 'adb');
}

// ---------------------------------------------------------------------------
// adb_forwardPort
// ---------------------------------------------------------------------------

export const forwardPortTool = {
  name: 'adb_forwardPort',
  description: `Manage ADB port forwarding: forward a local port on the host machine to a port or socket on the device.

Actions:
- add: Forward host tcp:<localPort> to device tcp:<remotePort> (or abstract:<socket>)
- remove: Remove forwarding for a specific local port
- remove-all: Remove all forwards
- list: List all active port forwards

Common use cases:
- Expose a device server (e.g. dev server, HTTP API) to localhost
- Forward a Chrome DevTools socket for inspection
- Create a tunnel for data transfer to/from the device

The device side can be tcp:<port>, localabstract:<name>, localreserved:<name>, or localfilesystem:<path>.`,
  inputSchema: {
    type: 'object' as const,
    properties: {
      action: {
        type: 'string',
        enum: ['add', 'remove', 'remove-all', 'list'],
        description: 'Forwarding action to perform'
      },
      localPort: {
        type: 'number',
        description: 'Host-side TCP port (required for add/remove actions)'
      },
      local: {
        type: 'string',
        description: 'Host-side local spec, e.g. "tcp:19999" or "localabstract:my_socket". Use this instead of localPort when you need a non-tcp or pre-formatted spec.'
      },
      remotePort: {
        type: 'number',
        description: 'Device-side TCP port to forward to (add action). Shorthand for remote: "tcp:<port>". Prefer this over remote for simple TCP forwarding.'
      },
      remote: {
        type: 'string',
        description: 'Device-side target, e.g. "tcp:8080", "localabstract:my_socket" (required for add if remotePort is not set)'
      },
      serial: {
        type: 'string',
        description: 'Optional device serial when multiple devices are connected'
      }
    },
    required: ['action']
  }
};

export interface ForwardPortArgs {
  action: 'add' | 'remove' | 'remove-all' | 'list';
  localPort?: number;
  local?: string;
  remotePort?: number;
  remote?: string;
  serial?: string;
}

export async function executeForwardPort(args: ForwardPortArgs): Promise<object> {
  const adb = getAdbExecutable();
  const effectiveSerial = args.serial ?? getAdbClient().getDeviceSerial();
  const serialArgs = effectiveSerial ? ['-s', effectiveSerial] : [];

  try {
    switch (args.action) {
      case 'list': {
        const { stdout } = await execa(adb, [...serialArgs, 'forward', '--list'], { reject: false });
        const forwards = (stdout || '')
          .split('\n')
          .map(l => l.trim())
          .filter(Boolean)
          .map(line => {
            const parts = line.split(/\s+/);
            return { serial: parts[0], local: parts[1], remote: parts[2] };
          });
        return { success: true, forwards };
      }

      case 'add': {
        if (!args.localPort && !args.local) {
          return { success: false, error: 'localPort or local is required for add action' };
        }
        const remoteSpec = args.remote ?? (args.remotePort ? `tcp:${args.remotePort}` : undefined);
        if (!remoteSpec) {
          return { success: false, error: 'remotePort or remote is required for add action (e.g. remotePort: 8080 or remote: "tcp:8080")' };
        }
        const localSpec = args.local ?? `tcp:${args.localPort}`;
        const { exitCode, stderr } = await execa(
          adb, [...serialArgs, 'forward', localSpec, remoteSpec], { reject: false }
        );
        if (exitCode !== 0) {
          return { success: false, error: stderr || 'adb forward failed' };
        }
        return {
          success: true,
          message: `Forwarding ${localSpec} → ${remoteSpec}`,
          local: localSpec,
          remote: remoteSpec
        };
      }

      case 'remove': {
        if (!args.localPort && !args.local) {
          return { success: false, error: 'localPort or local is required for remove action' };
        }
        const localSpec = args.local ?? `tcp:${args.localPort}`;
        const { exitCode, stderr } = await execa(
          adb, [...serialArgs, 'forward', '--remove', localSpec], { reject: false }
        );
        if (exitCode !== 0) {
          return { success: false, error: stderr || 'adb forward --remove failed' };
        }
        return { success: true, message: `Forward removed: ${localSpec}` };
      }

      case 'remove-all': {
        const { exitCode, stderr } = await execa(
          adb, [...serialArgs, 'forward', '--remove-all'], { reject: false }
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
      error: error instanceof Error ? error.message : String(error)
    };
  }
}

// ---------------------------------------------------------------------------
// adb_reversePort
// ---------------------------------------------------------------------------

export const reversePortTool = {
  name: 'adb_reversePort',
  description: `Manage ADB reverse port forwarding: forward a port on the device to a port on the host machine.

Actions:
- add: Reverse-forward device tcp:<remotePort> to host tcp:<localPort>
- remove: Remove a specific reverse forward from the device
- remove-all: Remove all reverse forwards
- list: List all active reverse forwards

Common use cases:
- Let an Android app reach a service running on your laptop (e.g. local dev server)
- Expose a host WebSocket server to the device without Wi-Fi configuration
- Tunnel Metro bundler or backend APIs to the app during development

Example: action=add remotePort=3000 localPort=3000  → device:tcp:3000 → host:tcp:3000`,
  inputSchema: {
    type: 'object' as const,
    properties: {
      action: {
        type: 'string',
        enum: ['add', 'remove', 'remove-all', 'list'],
        description: 'Reverse forwarding action to perform'
      },
      remotePort: {
        type: 'number',
        description: 'Device-side TCP port (required for add/remove actions)'
      },
      localPort: {
        type: 'number',
        description: 'Host-side TCP port to forward to (required for add)'
      },
      serial: {
        type: 'string',
        description: 'Optional device serial when multiple devices are connected'
      }
    },
    required: ['action']
  }
};

export interface ReversePortArgs {
  action: 'add' | 'remove' | 'remove-all' | 'list';
  remotePort?: number;
  localPort?: number;
  serial?: string;
}

export async function executeReversePort(args: ReversePortArgs): Promise<object> {
  const adb = getAdbExecutable();
  const effectiveSerial = args.serial ?? getAdbClient().getDeviceSerial();
  const serialArgs = effectiveSerial ? ['-s', effectiveSerial] : [];

  try {
    switch (args.action) {
      case 'list': {
        const { stdout } = await execa(adb, [...serialArgs, 'reverse', '--list'], { reject: false });
        const reverses = (stdout || '')
          .split('\n')
          .map(l => l.trim())
          .filter(Boolean)
          .map(line => {
            const parts = line.split(/\s+/);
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
        const { exitCode, stderr } = await execa(
          adb, [...serialArgs, 'reverse', remoteSpec, localSpec], { reject: false }
        );
        if (exitCode !== 0) {
          return { success: false, error: stderr || 'adb reverse failed' };
        }
        return {
          success: true,
          message: `Reverse forwarding device:${remoteSpec} → host:${localSpec}`,
          remote: remoteSpec,
          local: localSpec
        };
      }

      case 'remove': {
        if (!args.remotePort) {
          return { success: false, error: 'remotePort is required for remove action' };
        }
        const { exitCode, stderr } = await execa(
          adb, [...serialArgs, 'reverse', '--remove', `tcp:${args.remotePort}`], { reject: false }
        );
        if (exitCode !== 0) {
          return { success: false, error: stderr || 'adb reverse --remove failed' };
        }
        return { success: true, message: `Reverse forward removed: tcp:${args.remotePort}` };
      }

      case 'remove-all': {
        const { exitCode, stderr } = await execa(
          adb, [...serialArgs, 'reverse', '--remove-all'], { reject: false }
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
      error: error instanceof Error ? error.message : String(error)
    };
  }
}
