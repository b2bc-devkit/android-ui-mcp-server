/**
 * MCP Tool: ui_rotate
 * Rotate the device screen orientation
 */

import { getAdbClient } from '../../adb/adbClient.js';
import type { McpTool } from '../McpTool.js';

export interface RotateArgs {
  /** Target orientation: 'portrait', 'landscape', 'portrait_reverse', 'landscape_reverse', or 'auto'. */
  orientation: 'portrait' | 'landscape' | 'portrait_reverse' | 'landscape_reverse' | 'auto';
  /** Optional device serial when multiple devices are connected. */
  serial?: string;
}

/** Maps orientation names to Android `user_rotation` system setting values. */
const ROTATION_VALUES: Record<string, number> = {
  portrait: 0,
  landscape: 1,
  portrait_reverse: 2,
  landscape_reverse: 3,
};

/**
 * Implements the `ui_rotate` MCP tool.
 * Rotates the device screen orientation by setting the Android `user_rotation` system property.
 */
export class RotateTool implements McpTool {
  readonly name = 'ui_rotate';
  readonly description = `Rotate the device screen orientation.

Options:
- portrait: Normal portrait mode (0°)
- landscape: Landscape mode (90°)
- portrait_reverse: Upside-down portrait (180°)
- landscape_reverse: Reverse landscape (270°)
- auto: Enable auto-rotation

Useful for:
- Testing landscape layouts
- Responsive design testing
- Orientation-specific features`;
  readonly inputSchema = {
    type: 'object' as const,
    properties: {
      orientation: {
        type: 'string',
        enum: ['portrait', 'landscape', 'portrait_reverse', 'landscape_reverse', 'auto'],
        description: 'Target orientation',
      },
      serial: {
        type: 'string',
        description: 'Optional device serial to target when multiple Android devices are connected',
      },
    },
    required: ['orientation'],
  };

  /**
   * MCP entry point — delegates to {@link executeRotate}.
   * @param args - Raw arguments from the MCP client (validated against inputSchema).
   * @returns Tool result object with `success` boolean and data/error.
   */
  async execute(args: Record<string, unknown>): Promise<object> {
    return this.executeRotate(args as unknown as RotateArgs);
  }

  /**
   * Rotates the device screen to the specified orientation.
   * Disables auto-rotation first, then sets the user rotation and verifies the change.
   * @param args - Typed rotate arguments.
   * @returns Rotation result or error.
   */
  async executeRotate(args: RotateArgs): Promise<object> {
    const adb = getAdbClient(args.serial);

    try {
      if (args.orientation === 'auto') {
        // Enable accelerometer-based rotation
        await adb.shell('settings put system accelerometer_rotation 1');

        return {
          success: true,
          message: 'Auto-rotation enabled',
          orientation: 'auto',
          serial: args.serial,
        };
      }

      const rotationValue = ROTATION_VALUES[args.orientation];

      if (rotationValue === undefined) {
        return {
          success: false,
          error: `Invalid orientation: ${args.orientation}`,
        };
      }

      // Disable auto-rotation first
      await adb.shell('settings put system accelerometer_rotation 0');

      // Set the user rotation
      const result = await adb.shell(`settings put system user_rotation ${rotationValue}`);

      if (!result.success) {
        return {
          success: false,
          error: result.error || 'Failed to set rotation',
        };
      }

      // Give time for rotation to complete
      await new Promise((resolve) => setTimeout(resolve, 500));

      // Verify actual rotation — some apps or launchers may override it
      const checkResult = await adb.shell('settings get system user_rotation');
      const actualValue = parseInt((checkResult.output || '').trim(), 10);

      if (actualValue !== rotationValue) {
        return {
          success: true,
          message: `Rotation command sent to ${args.orientation}, but current rotation is still ${actualValue} (expected ${rotationValue}).`,
          warning:
            'Screen orientation did not change. The app may be overriding rotation, or auto-rotation is locked by system policy. Check Settings → Display → Screen rotation.',
          orientation: args.orientation,
          rotationValue,
          actualRotationValue: actualValue,
          serial: args.serial,
        };
      }

      return {
        success: true,
        message: `Screen rotated to ${args.orientation}`,
        orientation: args.orientation,
        rotationValue,
        serial: args.serial,
      };
    } catch (error: unknown) {
      const err = error as { message?: string };
      return {
        success: false,
        error: err.message || 'Failed to rotate screen',
      };
    }
  }
}
