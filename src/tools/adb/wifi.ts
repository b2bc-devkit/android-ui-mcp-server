/**
 * ADB WiFi connection tool
 */

import { getAdbClient } from '../../adb/adbClient.js';

export interface WifiConnectArgs {
  /** IP address of the device. Either 'ip', 'host', or 'address' may be used — they are equivalent. */
  ip?: string;
  host?: string;
  address?: string;
  port?: number;
}

export interface WifiDisconnectArgs {
  ip?: string;
  host?: string;
  address?: string;
  port?: number;
}

function buildAddress(ip: string, port?: number): string {
  const p = port ?? 5555;
  // If ip already contains a port (ip:port), use as-is
  return ip.includes(':') ? ip : `${ip}:${p}`;
}

export async function executeWifiConnect(args: WifiConnectArgs) {
  const address_str = args.address ?? args.ip ?? args.host;
  if (!address_str) {
    throw new Error('Either "address", "ip", or "host" parameter is required');
  }
  const adb = getAdbClient();
  const address = buildAddress(address_str, args.port);
  const result = await adb.connectWifi(address);

  if (result.success) {
    return {
      success: true,
      message: `Connected to device at ${address}`,
      address,
      output: result.output
    };
  } else {
    throw new Error(result.error || `Failed to connect to ${address} via WiFi`);
  }
}

export async function executeWifiDisconnect(args: WifiDisconnectArgs) {
  const adb = getAdbClient();
  const rawIp = args.address ?? args.ip ?? args.host;
  const address = rawIp ? buildAddress(rawIp, args.port) : undefined;
  const result = await adb.disconnectWifi(address);

  // Disconnect is idempotent: if the device was already disconnected, the end state is the same.
  // Only propagate a genuine failure (ADB server unreachable, etc.) — not "device not found".
  const isNotFoundError = !result.success && (result.error?.includes('not found') || result.error?.includes('no such device'));
  return {
    success: result.success || isNotFoundError,
    message: address
      ? `Disconnected from ${address}`
      : 'Disconnected from current device',
    output: result.output,
    ...(result.success ? {} : isNotFoundError ? { note: 'Device was already disconnected' } : { error: result.error })
  };
}

export const wifiConnectTool = {
  name: 'adb_wifi_connect',
  description: 'Connect to an Android device via ADB WiFi. Device must have ADB over WiFi enabled.',
  inputSchema: {
    type: 'object' as const,
    properties: {
      ip: {
        type: 'string',
        description: 'IP address of the device, e.g. "192.168.1.100". Can also include port as "192.168.1.100:5555". Alias for "address" and "host".'
      },
      host: {
        type: 'string',
        description: 'Hostname or IP address of the device. Alias for "address" and "ip" — any one may be used.'
      },
      address: {
        type: 'string',
        description: 'IP address or host:port of the device, e.g. "192.168.1.100" or "192.168.1.100:5555". Preferred alias for "ip" and "host".'
      },
      port: {
        type: 'number',
        description: 'ADB port on the device (default: 5555)'
      }
    },
    required: []
  }
};

export const wifiDisconnectTool = {
  name: 'adb_wifi_disconnect',
  description: 'Disconnect from an ADB WiFi device.',
  inputSchema: {
    type: 'object' as const,
    properties: {
      ip: {
        type: 'string',
        description: 'IP address to disconnect from. Alias for "address". Omit to disconnect from all WiFi devices.'
      },
      address: {
        type: 'string',
        description: 'IP address or host:port to disconnect from, e.g. "192.168.1.100" or "192.168.1.100:5555". Omit to disconnect from all WiFi devices.'
      },
      port: {
        type: 'number',
        description: 'ADB port (default: 5555)'
      }
    },
    required: []
  }
};
