/**
 * MCP Tool: ui_getDeviceInfo
 * Get comprehensive device information
 */

import { getAdbClient } from '../../adb/adbClient.js';
import type { McpTool } from '../McpTool.js';

const PHYSICAL_SIZE_RE = /Physical size: (\d+)x(\d+)/;
const OVERRIDE_SIZE_RE = /Override size: (\d+)x(\d+)/;
const PHYSICAL_DENSITY_RE = /Physical density: (\d+)/;
const SURFACE_ORIENTATION_RE = /SurfaceOrientation: (\d)/;
const BATTERY_LEVEL_RE = /level: (\d+)/;

export interface GetDeviceInfoArgs {
  /** Optional device serial when multiple devices are connected. */
  serial?: string;
}

interface StaticDeviceInfo {
  model: string;
  manufacturer: string;
  androidVersion: string;
  sdkVersion: string;
  screenSize: string;
  density: string;
  serial: string;
}

const staticDeviceInfoCache = new Map<string, StaticDeviceInfo>();

/**
 * Implements the `ui_getDeviceInfo` MCP tool.
 * Gathers comprehensive device information (model, manufacturer, Android version, SDK,
 * screen resolution, density, orientation, battery level, memory) via ADB `getprop` and `dumpsys`.
 */
export class GetDeviceInfoTool implements McpTool {
  readonly name = 'ui_getDeviceInfo';
  readonly description = `Get comprehensive information about the connected Android device.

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
- Generating test reports`;
  readonly inputSchema = {
    type: 'object' as const,
    properties: {
      serial: {
        type: 'string',
        description: 'Optional device serial to target when multiple Android devices are connected',
      },
    },
    required: [],
  };

  /**
   * MCP entry point — delegates to {@link executeGetDeviceInfo}.
   * @param args - Raw arguments from the MCP client (validated against inputSchema).
   * @returns Tool result object with `success` boolean and device info/error.
   */
  async execute(args: Record<string, unknown>): Promise<object> {
    return this.executeGetDeviceInfo(args as unknown as GetDeviceInfoArgs);
  }

  /**
   * Performs the device info retrieval on the device.
   * Runs multiple ADB shell commands in parallel (getprop, wm size, wm density,
   * dumpsys battery, /proc/meminfo) and parses the results into a structured object.
   * @param args - Typed get-device-info arguments.
   * @returns Device info with model, Android version, screen, battery, and memory details, or error.
   */
  // biome-ignore lint/complexity/noExcessiveCognitiveComplexity: device info aggregator querying model, Android version, screen, battery, and memory
  async executeGetDeviceInfo(args: GetDeviceInfoArgs): Promise<object> {
    const adb = getAdbClient(args.serial);

    try {
      const targetSerial = args.serial || adb.getDeviceSerial() || '';
      const cached = targetSerial ? staticDeviceInfoCache.get(targetSerial) : null;

      let modelResult: { success: boolean; output?: string; error?: string };
      let manufacturerResult: { success: boolean; output?: string; error?: string };
      let androidVersionResult: { success: boolean; output?: string; error?: string };
      let sdkVersionResult: { success: boolean; output?: string; error?: string };
      let screenSizeResult: { success: boolean; output?: string; error?: string };
      let densityResult: { success: boolean; output?: string; error?: string };
      let serialResult: { success: boolean; output?: string; error?: string };

      let orientationResult: { success: boolean; output?: string; error?: string };
      let batteryResult: { success: boolean; output?: string; error?: string };
      let memoryResult: { success: boolean; output?: string; error?: string };

      if (cached) {
        modelResult = { success: true, output: cached.model };
        manufacturerResult = { success: true, output: cached.manufacturer };
        androidVersionResult = { success: true, output: cached.androidVersion };
        sdkVersionResult = { success: true, output: cached.sdkVersion };
        screenSizeResult = { success: true, output: cached.screenSize };
        densityResult = { success: true, output: cached.density };
        serialResult = { success: true, output: cached.serial };

        [orientationResult, batteryResult, memoryResult] = await Promise.all([
          adb.shell('dumpsys input | grep SurfaceOrientation'),
          adb.shell('dumpsys battery | grep level'),
          adb.shell('cat /proc/meminfo | head -3'),
        ]);
      } else {
        // Gather various device properties
        [
          modelResult,
          manufacturerResult,
          androidVersionResult,
          sdkVersionResult,
          screenSizeResult,
          densityResult,
          orientationResult,
          batteryResult,
          memoryResult,
          serialResult,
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
          adb.shell('getprop ro.serialno'),
        ]);

        const resolvedSerial = targetSerial || serialResult.output?.trim() || '';
        if (
          resolvedSerial &&
          modelResult.success &&
          manufacturerResult.success &&
          androidVersionResult.success &&
          sdkVersionResult.success &&
          screenSizeResult.success &&
          densityResult.success &&
          serialResult.success
        ) {
          staticDeviceInfoCache.set(resolvedSerial, {
            model: modelResult.output || '',
            manufacturer: manufacturerResult.output || '',
            androidVersion: androidVersionResult.output || '',
            sdkVersion: sdkVersionResult.output || '',
            screenSize: screenSizeResult.output || '',
            density: densityResult.output || '',
            serial: serialResult.output || '',
          });
        }
      }

      // Parse screen size
      let screenWidth = 0;
      let screenHeight = 0;
      let logicalWidth: number | undefined;
      let logicalHeight: number | undefined;
      if (screenSizeResult.success && screenSizeResult.output) {
        const sizeMatch = screenSizeResult.output.match(PHYSICAL_SIZE_RE);
        if (sizeMatch) {
          screenWidth = parseInt(sizeMatch[1], 10);
          screenHeight = parseInt(sizeMatch[2], 10);
        }
        const overrideMatch = screenSizeResult.output.match(OVERRIDE_SIZE_RE);
        if (overrideMatch) {
          logicalWidth = parseInt(overrideMatch[1], 10);
          logicalHeight = parseInt(overrideMatch[2], 10);
        }
      }

      // Parse density
      let density = 0;
      if (densityResult.success && densityResult.output) {
        const densityMatch = densityResult.output.match(PHYSICAL_DENSITY_RE);
        if (densityMatch) {
          density = parseInt(densityMatch[1], 10);
        }
      }

      // Parse orientation
      let orientation = 'portrait';
      if (orientationResult.success && orientationResult.output) {
        const orientMatch = orientationResult.output.match(SURFACE_ORIENTATION_RE);
        if (orientMatch) {
          const orientValue = parseInt(orientMatch[1], 10);
          orientation = orientValue === 0 || orientValue === 2 ? 'portrait' : 'landscape';
        }
      }

      // Parse battery level
      let batteryLevel = -1;
      if (batteryResult.success && batteryResult.output) {
        const batteryMatch = batteryResult.output.match(BATTERY_LEVEL_RE);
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
            totalMemory = `${line.replace(/[^0-9]/g, '')} kB`;
          } else if (line.includes('MemFree')) {
            freeMemory = `${line.replace(/[^0-9]/g, '')} kB`;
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
            sdk: sdkVersionResult.output?.trim() || 'Unknown',
          },
          screen: {
            width: screenWidth,
            height: screenHeight,
            ...(logicalWidth !== undefined ? { logicalWidth, logicalHeight } : {}),
            density,
            orientation,
          },
          battery: {
            level: batteryLevel,
          },
          memory: {
            total: totalMemory,
            free: freeMemory,
          },
        },
      };
    } catch (error: unknown) {
      const err = error as { message?: string };
      return {
        success: false,
        error: err.message || 'Failed to get device info',
      };
    }
  }
}
