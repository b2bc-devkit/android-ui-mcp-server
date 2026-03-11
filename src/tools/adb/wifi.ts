/**
 * ADB WiFi connection tool
 */

import { getAdbClient } from '../../adb/adbClient.js';

export interface WifiConnectArgs {
  /** IP address of the device. Either 'ip' or 'host' may be used — they are equivalent. */
  ip?: string;
  host?: string;
  port?: number;
}

export interface WifiDisconnectArgs {
  ip?: string;
  host?: string;
  port?: number;
}

function buildAddress(ip: string, port?: number): string {
  const p = port ?? 5555;
  // If ip already contains a port (ip:port), use as-is
  return ip.includes(':') ? ip : `${ip}:${p}`;
}

export async function executeWifiConnect(args: WifiConnectArgs) {
  const address_str = args.ip ?? args.host;
  if (!address_str) {
    throw new Error('Either "ip" or "host" parameter is required');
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
  const rawIp = args.ip ?? args.host;
  const address = rawIp ? buildAddress(rawIp, args.port) : undefined;
  const result = await adb.disconnectWifi(address);

  return {
    success: result.success,
    message: address
      ? `Disconnected from ${address}`
      : 'Disconnected from current device',
    output: result.output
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
        description: 'IP address of the device, e.g. "192.168.1.100". Can also include port as "192.168.1.100:5555". Alias for "host".'
      },
      host: {
        type: 'string',
        description: 'Hostname or IP address of the device. Alias for "ip" — either one may be used.'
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
        description: 'IP address to disconnect from. Omit to disconnect from all WiFi devices.'
      },
      port: {
        type: 'number',
        description: 'ADB port (default: 5555)'
      }
    },
    required: []
  }
};
