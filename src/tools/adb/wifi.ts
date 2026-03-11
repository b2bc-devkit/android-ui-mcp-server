/**
 * ADB WiFi connection tool
 */

import { getAdbClient } from '../../adb/adbClient.js';

export interface WifiConnectArgs {
  host: string;
  port?: number;
}

export interface WifiDisconnectArgs {
  host?: string;
  port?: number;
}

function buildAddress(host: string, port?: number): string {
  const p = port ?? 5555;
  // If host already contains a port (host:port), use as-is
  return host.includes(':') ? host : `${host}:${p}`;
}

export async function executeWifiConnect(args: WifiConnectArgs) {
  const adb = getAdbClient();
  const address = buildAddress(args.host, args.port);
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
  const address = args.host ? buildAddress(args.host, args.port) : undefined;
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
      host: {
        type: 'string',
        description: 'IP address of the device, e.g. "192.168.1.100". Can also include port as "192.168.1.100:5555".'
      },
      port: {
        type: 'number',
        description: 'ADB port on the device (default: 5555)'
      }
    },
    required: ['host']
  }
};

export const wifiDisconnectTool = {
  name: 'adb_wifi_disconnect',
  description: 'Disconnect from an ADB WiFi device.',
  inputSchema: {
    type: 'object' as const,
    properties: {
      host: {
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
