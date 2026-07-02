/**
 * MCP Tool: adb_devices
 * List connected Android devices
 */

import { getAdbClient } from '../../adb/adbClient.js';
import type { McpTool } from '../McpTool.js';

export interface DevicesArgs {
  // No arguments — this tool lists all connected devices.
}

/**
 * Implements the `adb_devices` MCP tool.
 * Lists all connected Android devices with their status and version info.
 */
export class DevicesTool implements McpTool {
  readonly name = 'adb_devices';
  readonly description = 'List all connected Android devices with their status (device, offline, unauthorized, etc.)';
  readonly inputSchema = {
    type: 'object' as const,
    properties: {},
    required: []
  };

  /**
   * MCP entry point — delegates to {@link executeDevices}.
   * @param args - Raw arguments from the MCP client (validated against inputSchema).
   * @returns Tool result object with `success` boolean and data/error.
   */
  async execute(args: Record<string, unknown>): Promise<object> {
    return this.executeDevices(args as unknown as DevicesArgs);
  }

  /**
   * Lists all connected Android devices with enriched metadata.
   * Queries Android version for each device in the "device" state.
   * @param _args - Typed devices arguments (unused — no parameters needed).
   * @returns `{ success, deviceCount, devices }` on success, `{ success: false, error }` on failure.
   */
  async executeDevices(_args: DevicesArgs): Promise<object> {
    const adb = getAdbClient();

    try {
      const devices = await adb.listDevices();

      const enriched = await Promise.all(
        devices.map(async (d) => {
          let androidVersion: string | undefined;
          if (d.state === 'device') {
            const versionResult = await getAdbClient(d.serial).shell('getprop ro.build.version.release');
            if (versionResult.success && versionResult.output) {
              androidVersion = versionResult.output.trim();
            }
          }
          return {
            serial: d.serial,
            state: d.state,
            product: d.product,
            model: d.model,
            device: d.device,
            ...(androidVersion !== undefined ? { androidVersion } : {})
          };
        })
      );

      return {
        success: true,
        deviceCount: devices.length,
        devices: enriched
      };
    } catch (error: unknown) {
      const err = error as { message?: string };
      return {
        success: false,
        error: err.message || 'Failed to list devices'
      };
    }
  }
}
