/**
 * MCP Tool: ui_pressKey
 * Send key events to Android device
 */

import { getAdbClient } from '../../adb/adbClient.js';
import type { McpTool } from '../McpTool.js';

const KEYCODE_PREFIX_RE = /^keycode_/;
const DIGITS_ONLY_RE = /^\d+$/;

// Common Android key codes — maps friendly key names to their numeric KEYCODE values.
const KEY_CODES: Record<string, number> = {
  home: 3,
  back: 4,
  call: 5,
  endcall: 6,
  '0': 7,
  '1': 8,
  '2': 9,
  '3': 10,
  '4': 11,
  '5': 12,
  '6': 13,
  '7': 14,
  '8': 15,
  '9': 16,
  volume_up: 24,
  volume_down: 25,
  power: 26,
  camera: 27,
  clear: 28,
  a: 29,
  b: 30,
  c: 31,
  d: 32,
  e: 33,
  f: 34,
  g: 35,
  h: 36,
  i: 37,
  j: 38,
  k: 39,
  l: 40,
  m: 41,
  n: 42,
  o: 43,
  p: 44,
  q: 45,
  r: 46,
  s: 47,
  t: 48,
  u: 49,
  v: 50,
  w: 51,
  x: 52,
  y: 53,
  z: 54,
  comma: 55,
  period: 56,
  alt_left: 57,
  alt_right: 58,
  shift_left: 59,
  shift_right: 60,
  tab: 61,
  space: 62,
  enter: 66,
  delete: 67,
  backspace: 67,
  del: 67,
  grave: 68,
  minus: 69,
  equals: 70,
  left_bracket: 71,
  right_bracket: 72,
  backslash: 73,
  semicolon: 74,
  apostrophe: 75,
  slash: 76,
  at: 77,
  menu: 82,
  notification: 83,
  search: 84,
  media_play_pause: 85,
  media_stop: 86,
  media_next: 87,
  media_previous: 88,
  mute: 91,
  page_up: 92,
  page_down: 93,
  dpad_up: 19,
  dpad_down: 20,
  dpad_left: 21,
  dpad_right: 22,
  dpad_center: 23,
  escape: 111,
  ctrl_left: 113,
  ctrl_right: 114,
  f1: 131,
  f2: 132,
  f3: 133,
  f4: 134,
  f5: 135,
  f6: 136,
  f7: 137,
  f8: 138,
  f9: 139,
  f10: 140,
  f11: 141,
  f12: 142,
  num_lock: 143,
  info: 165,
  settings: 176,
  app_switch: 187,
  screenshot: 120,
  wakeup: 224,
  sleep: 223,
  brightness_up: 221,
  brightness_down: 220,
  cut: 277,
  copy: 278,
  paste: 279,
};

export interface PressKeyArgs {
  /** Key name (e.g., "home", "back", "enter"), KEYCODE_* prefixed name, or numeric key code. */
  key: string;
  /** Optional device serial when multiple devices are connected. */
  serial?: string;
}

/**
 * Implements the `ui_pressKey` MCP tool.
 * Sends a key event to the Android device by resolving a key name or numeric code to an Android KEYCODE.
 */
export class PressKeyTool implements McpTool {
  readonly name = 'ui_pressKey';
  readonly description = `Send a key event to the Android device.

Common keys:
- Navigation: home, back, menu, app_switch, dpad_up/down/left/right/center
- Text: enter, tab, space, delete/backspace, escape
- Volume: volume_up, volume_down, mute
- Media: media_play_pause, media_stop, media_next, media_previous
- System: power, wakeup, sleep, screenshot, settings
- Letters: a-z (lowercase)
- F-keys: f1-f12
- Other: cut, copy, paste

Accepts: key name, KEYCODE_* prefixed name (e.g. "KEYCODE_VOLUME_UP"), or numeric code.`;
  readonly inputSchema = {
    type: 'object' as const,
    properties: {
      key: {
        type: 'string',
        description: 'Key name (e.g., "home", "back", "enter") or numeric key code',
      },
      serial: {
        type: 'string',
        description: 'Optional device serial to target when multiple Android devices are connected',
      },
    },
    required: ['key'],
  };

  /**
   * MCP entry point — delegates to {@link executePressKey}.
   * @param args - Raw arguments from the MCP client (validated against inputSchema).
   * @returns Tool result object with `success` boolean and data/error.
   */
  async execute(args: Record<string, unknown>): Promise<object> {
    return this.executePressKey(args as unknown as PressKeyArgs);
  }

  /**
   * Resolves the key name or numeric code and sends the corresponding key event to the device.
   * @param args - Typed press-key arguments.
   * @returns Key press result or error.
   */
  async executePressKey(args: PressKeyArgs): Promise<object> {
    const adb = getAdbClient(args.serial);

    try {
      if (!args.key) {
        return {
          success: false,
          error: 'Key is required',
        };
      }

      // Resolve key code — strip KEYCODE_ prefix and normalize to lowercase
      let keyCode: number | string;
      const keyLower = args.key.toLowerCase().replace(KEYCODE_PREFIX_RE, '');

      if (KEY_CODES[keyLower] !== undefined) {
        keyCode = KEY_CODES[keyLower];
      } else if (DIGITS_ONLY_RE.test(args.key)) {
        keyCode = parseInt(args.key, 10);
      } else {
        return {
          success: false,
          error: `Unknown key: ${args.key}`,
          availableKeys: Object.keys(KEY_CODES),
        };
      }

      const result = await adb.keyEvent(keyCode);

      if (!result.success) {
        return {
          success: false,
          error: result.error,
        };
      }

      return {
        success: true,
        message: `Pressed key: ${args.key}`,
        keyCode,
        serial: args.serial,
      };
    } catch (error: unknown) {
      const err = error as { message?: string };
      return {
        success: false,
        error: err.message || 'Press key failed',
      };
    }
  }
}
