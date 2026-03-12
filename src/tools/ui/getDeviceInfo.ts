/**
 * MCP Tool: ui_getDeviceInfo
 * Get comprehensive device information
 */

import { getAdbClient } from '../../adb/adbClient.js';

export const getDeviceInfoTool = {
  name: 'ui_getDeviceInfo',
  description: `Get comprehensive information about the connected Android device.

Returns:
- Model name
- Android version
- Screen resolution
- DPI
- Screen orientation
- Battery level
- Available memory

Useful for:
- Adapting automation strategies to device
- Debugging device-specific issues
- Generating test reports`,
  inputSchema: {
    type: 'object' as const,
    properties: {
      serial: {
        type: 'string',
        description: 'Optional device serial to target when multiple Android devices are connected'
      }
    },
    required: []
  }
};

export interface GetDeviceInfoArgs {
  serial?: string;
}

export async function executeGetDeviceInfo(args: GetDeviceInfoArgs): Promise<object> {
  const adb = getAdbClient(args.serial);
  
  try {
    // Gather various device properties
    const [
      modelResult,
      manufacturerResult,
      androidVersionResult,
      sdkVersionResult,
      screenSizeResult,
      densityResult,
      orientationResult,
      batteryResult,
      memoryResult,
      serialResult
    ] = await Promise.all([
      adb.shell('getprop ro.product.model'),
      adb.shell('getprop ro.product.manufacturer'),
      adb.shell('getprop ro.build.version.release'),
      adb.shell('getprop ro.build.version.sdk'),
      adb.shell('wm size'),
      adb.shell('wm density'),
      adb.shell('dumpsys input | grep SurfaceOrientation'),
      adb.shell('dumpsys battery | grep level'),
      adb.shell('cat /proc/meminfo | head -3'),
      adb.shell('getprop ro.serialno')
    ]);
    
    // Parse screen size
    let screenWidth = 0;
    let screenHeight = 0;
    let logicalWidth: number | undefined;
    let logicalHeight: number | undefined;
    if (screenSizeResult.success && screenSizeResult.output) {
      const sizeMatch = screenSizeResult.output.match(/Physical size: (\d+)x(\d+)/);
      if (sizeMatch) {
        screenWidth = parseInt(sizeMatch[1], 10);
        screenHeight = parseInt(sizeMatch[2], 10);
      }
      const overrideMatch = screenSizeResult.output.match(/Override size: (\d+)x(\d+)/);
      if (overrideMatch) {
        logicalWidth = parseInt(overrideMatch[1], 10);
        logicalHeight = parseInt(overrideMatch[2], 10);
      }
    }
    
    // Parse density
    let density = 0;
    if (densityResult.success && densityResult.output) {
      const densityMatch = densityResult.output.match(/Physical density: (\d+)/);
      if (densityMatch) {
        density = parseInt(densityMatch[1], 10);
      }
    }
    
    // Parse orientation
    let orientation = 'portrait';
    if (orientationResult.success && orientationResult.output) {
      const orientMatch = orientationResult.output.match(/SurfaceOrientation: (\d)/);
      if (orientMatch) {
        const orientValue = parseInt(orientMatch[1], 10);
        orientation = orientValue === 0 || orientValue === 2 ? 'portrait' : 'landscape';
      }
    }
    
    // Parse battery level
    let batteryLevel = -1;
    if (batteryResult.success && batteryResult.output) {
      const batteryMatch = batteryResult.output.match(/level: (\d+)/);
      if (batteryMatch) {
        batteryLevel = parseInt(batteryMatch[1], 10);
      }
    }
    
    // Parse memory info
    let totalMemory = '';
    let freeMemory = '';
    if (memoryResult.success && memoryResult.output) {
      const memLines = memoryResult.output.split('\n');
      for (const line of memLines) {
        if (line.includes('MemTotal')) {
          totalMemory = line.replace(/[^0-9]/g, '') + ' kB';
        } else if (line.includes('MemFree')) {
          freeMemory = line.replace(/[^0-9]/g, '') + ' kB';
        }
      }
    }
    
    return {
      success: true,
      serial: args.serial,
      device: {
        model: modelResult.output?.trim() || 'Unknown',
        manufacturer: manufacturerResult.output?.trim() || 'Unknown',
        serial: serialResult.output?.trim() || 'Unknown',
        android: {
          version: androidVersionResult.output?.trim() || 'Unknown',
          sdk: sdkVersionResult.output?.trim() || 'Unknown'
        },
        screen: {
          width: screenWidth,
          height: screenHeight,
          ...(logicalWidth !== undefined ? { logicalWidth, logicalHeight } : {}),
          density,
          orientation
        },
        battery: {
          level: batteryLevel
        },
        memory: {
          total: totalMemory,
          free: freeMemory
        }
      }
    };
  } catch (error: unknown) {
    const err = error as { message?: string };
    return {
      success: false,
      error: err.message || 'Failed to get device info'
    };
  }
}
