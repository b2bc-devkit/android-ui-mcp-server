/**
 * MCP Tool: adb_devices
 * List connected Android devices
 */

import { getAdbClient } from '../../adb/adbClient.js';

export const devicesTool = {
  name: 'adb_devices',
  description: 'List all connected Android devices with their status (device, offline, unauthorized, etc.)',
  inputSchema: {
    type: 'object' as const,
    properties: {},
    required: []
  }
};

export interface DevicesArgs {
  // No arguments
}

export async function executeDevices(_args: DevicesArgs): Promise<object> {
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
