/**
 * MCP Tool: adb_wifi_connect
 * Connect to an Android device via ADB WiFi.
 */

import { getAdbClient } from '../../adb/adbClient.js';
import type { McpTool } from '../McpTool.js';

export interface WifiConnectArgs {
  /** IP address of the device. Either 'ip', 'host', or 'address' may be used — they are equivalent. */
  ip?: string;
  /** Hostname or IP address of the device. Alias for 'address' and 'ip'. */
  host?: string;
  /** IP address or host:port of the device. Preferred alias for 'ip' and 'host'. */
  address?: string;
  /** ADB port on the device (default: 5555). */
  port?: number;
}

/**
 * Builds a host:port address string from an IP and optional port.
 * @param ip - The IP address or host (may already include a port).
 * @param port - Optional port number (default: 5555).
 * @returns The combined address string.
 */
function buildAddress(ip: string, port?: number): string {
  const p = port ?? 5555;
  // If ip already contains a port (ip:port), use as-is
  return ip.includes(':') ? ip : `${ip}:${p}`;
}

/**
 * Implements the `adb_wifi_connect` MCP tool.
 * Connects to an Android device via ADB WiFi.
 */
export class WifiConnectTool implements McpTool {
  readonly name = 'adb_wifi_connect';
  readonly description =
    'Connect to an Android device via ADB WiFi. Device must have ADB over WiFi enabled.';
  readonly inputSchema = {
    type: 'object' as const,
    properties: {
      ip: {
        type: 'string',
        description:
          'IP address of the device, e.g. "192.168.1.100". Can also include port as "192.168.1.100:5555". Alias for "address" and "host".',
      },
      host: {
        type: 'string',
        description:
          'Hostname or IP address of the device. Alias for "address" and "ip" — any one may be used.',
      },
      address: {
        type: 'string',
        description:
          'IP address or host:port of the device, e.g. "192.168.1.100" or "192.168.1.100:5555". Preferred alias for "ip" and "host".',
      },
      port: {
        type: 'number',
        description: 'ADB port on the device (default: 5555)',
      },
    },
    required: [],
  };

  /**
   * MCP entry point — delegates to {@link executeWifiConnect}.
   * @param args - Raw arguments from the MCP client (validated against inputSchema).
   * @returns Tool result object with `success` boolean and data/error.
   */
  async execute(args: Record<string, unknown>): Promise<object> {
    return this.executeWifiConnect(args as unknown as WifiConnectArgs);
  }

  /**
   * Connects to an Android device via ADB WiFi.
   * Resolves the address from ip/host/address aliases and connects via the ADB client.
   * @param args - Typed wifi connect arguments.
   * @returns `{ success, message, address, output }` on success; throws on failure.
   */
  async executeWifiConnect(args: WifiConnectArgs): Promise<object> {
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
        output: result.output,
      };
    } else {
      throw new Error(result.error || `Failed to connect to ${address} via WiFi`);
    }
  }
}
