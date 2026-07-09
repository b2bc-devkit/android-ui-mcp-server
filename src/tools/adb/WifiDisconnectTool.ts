/**
 * MCP Tool: adb_wifi_disconnect
 * Disconnect from an ADB WiFi device.
 */

import { getAdbClient } from '../../adb/adbClient.js';
import type { McpTool } from '../McpTool.js';

export interface WifiDisconnectArgs {
  /** IP address to disconnect from. Alias for 'address'. Omit to disconnect from all WiFi devices. */
  ip?: string;
  /** Hostname or IP address to disconnect from. Alias for 'address'. */
  host?: string;
  /** IP address or host:port to disconnect from. Omit to disconnect from all WiFi devices. */
  address?: string;
  /** ADB port (default: 5555). */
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
 * Implements the `adb_wifi_disconnect` MCP tool.
 * Disconnects from an ADB WiFi device.
 */
export class WifiDisconnectTool implements McpTool {
  readonly name = 'adb_wifi_disconnect';
  readonly description = 'Disconnect from an ADB WiFi device.';
  readonly inputSchema = {
    type: 'object' as const,
    properties: {
      ip: {
        type: 'string',
        description:
          'IP address to disconnect from. Alias for "address". Omit to disconnect from all WiFi devices.',
      },
      address: {
        type: 'string',
        description:
          'IP address or host:port to disconnect from, e.g. "192.168.1.100" or "192.168.1.100:5555". Omit to disconnect from all WiFi devices.',
      },
      port: {
        type: 'number',
        description: 'ADB port (default: 5555)',
      },
    },
    required: [],
  };

  /**
   * MCP entry point — delegates to {@link executeWifiDisconnect}.
   * @param args - Raw arguments from the MCP client (validated against inputSchema).
   * @returns Tool result object with `success` boolean and data/error.
   */
  async execute(args: Record<string, unknown>): Promise<object> {
    return this.executeWifiDisconnect(args as unknown as WifiDisconnectArgs);
  }

  /**
   * Disconnects from an ADB WiFi device.
   * Treats "device not found" as success since disconnect is idempotent.
   * @param args - Typed wifi disconnect arguments.
   * @returns `{ success, message, output, ... }` with idempotent handling.
   */
  async executeWifiDisconnect(args: WifiDisconnectArgs): Promise<object> {
    const adb = getAdbClient();
    const rawIp = args.address ?? args.ip ?? args.host;
    const address = rawIp ? buildAddress(rawIp, args.port) : undefined;
    const result = await adb.disconnectWifi(address);

    // Disconnect is idempotent: if the device was already disconnected, the end state is the same.
    // Only propagate a genuine failure (ADB server unreachable, etc.) — not "device not found".
    const isNotFoundError =
      !result.success &&
      (result.error?.includes('not found') || result.error?.includes('no such device'));
    return {
      success: result.success || isNotFoundError,
      message: address ? `Disconnected from ${address}` : 'Disconnected from current device',
      output: result.output,
      ...(result.success
        ? {}
        : isNotFoundError
          ? { note: 'Device was already disconnected' }
          : { error: result.error }),
    };
  }
}
