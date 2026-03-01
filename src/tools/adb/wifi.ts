/**
 * ADB WiFi connection tool
 */

import { getAdbClient } from '../../adb/adbClient.js';

export interface WifiConnectArgs {
  ipAddress: string;
}

export interface WifiDisconnectArgs {
  ipAddress?: string;
}

export async function executeWifiConnect(args: WifiConnectArgs) {
  const adb = getAdbClient();
  const result = await adb.connectWifi(args.ipAddress);
  
  if (result.success) {
    return {
      success: true,
      message: `Connected to device at ${args.ipAddress}`,
      output: result.output
    };
  } else {
    throw new Error(result.error || 'Failed to connect via WiFi');
  }
}

export async function executeWifiDisconnect(args: WifiDisconnectArgs) {
  const adb = getAdbClient();
  const result = await adb.disconnectWifi(args.ipAddress);
  
  return {
    success: result.success,
    message: args.ipAddress 
      ? `Disconnected from ${args.ipAddress}` 
      : 'Disconnected from current device',
    output: result.output
  };
}

export const wifiConnectTool = {
  name: 'adb_wifi_connect',
  description: 'Connect to an Android device via ADB WiFi. Device must have ADB over WiFi enabled. Default port is 5555 if not specified.',
  inputSchema: {
    type: 'object' as const,
    properties: {
      ipAddress: {
        type: 'string',
        description: 'IP address with optional port (e.g., 192.168.1.100:5555 or 192.168.1.100). Default port is 5555.'
      }
    },
    required: ['ipAddress']
  }
};

export const wifiDisconnectTool = {
  name: 'adb_wifi_disconnect',
  description: 'Disconnect from an ADB WiFi device',
  inputSchema: {
    type: 'object' as const,
    properties: {
      ipAddress: {
        type: 'string',
        description: 'IP address to disconnect from (optional, disconnects from current device if not specified)'
      }
    },
    required: []
  }
};
