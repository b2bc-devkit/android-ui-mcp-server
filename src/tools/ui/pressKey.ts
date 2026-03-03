/**
 * MCP Tool: ui_pressKey
 * Send key events to Android device
 */

import { getAdbClient } from '../../adb/adbClient.js';

// Common Android key codes
const KEY_CODES: Record<string, number> = {
  'home': 3,
  'back': 4,
  'call': 5,
  'endcall': 6,
  'volume_up': 24,
  'volume_down': 25,
  'power': 26,
  'camera': 27,
  'clear': 28,
  'menu': 82,
  'search': 84,
  'media_play_pause': 85,
  'media_stop': 86,
  'media_next': 87,
  'media_previous': 88,
  'mute': 91,
  'page_up': 92,
  'page_down': 93,
  'enter': 66,
  'tab': 61,
  'space': 62,
  'delete': 67,
  'escape': 111,
  'app_switch': 187,
  'settings': 176,
  'notification': 83,
  'wakeup': 224,
  'sleep': 223,
  'screenshot': 120
};

export const pressKeyTool = {
  name: 'ui_pressKey',
  description: `Send a key event to the Android device.

Common keys:
- home, back, menu
- enter, tab, space, delete
- volume_up, volume_down, mute
- power, wakeup, sleep
- app_switch (recent apps)
- screenshot

You can also use numeric key codes directly.`,
  inputSchema: {
    type: 'object' as const,
    properties: {
      key: {
        type: 'string',
        description: 'Key name (e.g., "home", "back", "enter") or numeric key code'
      },
      serial: {
        type: 'string',
        description: 'Optional device serial to target when multiple Android devices are connected'
      }
    },
    required: ['key']
  }
};

export interface PressKeyArgs {
  key: string;
  serial?: string;
}

export async function executePressKey(args: PressKeyArgs): Promise<object> {
  const adb = getAdbClient(args.serial);
  
  try {
    if (!args.key) {
      return {
        success: false,
        error: 'Key is required'
      };
    }
    
    // Resolve key code
    let keyCode: number | string;
    const keyLower = args.key.toLowerCase();
    
    if (KEY_CODES[keyLower] !== undefined) {
      keyCode = KEY_CODES[keyLower];
    } else if (/^\d+$/.test(args.key)) {
      keyCode = parseInt(args.key, 10);
    } else {
      return {
        success: false,
        error: `Unknown key: ${args.key}`,
        availableKeys: Object.keys(KEY_CODES)
      };
    }
    
    const result = await adb.keyEvent(keyCode);
    
    if (!result.success) {
      return {
        success: false,
        error: result.error
      };
    }
    
    return {
      success: true,
      message: `Pressed key: ${args.key}`,
      keyCode,
      serial: args.serial
    };
  } catch (error: unknown) {
    const err = error as { message?: string };
    return {
      success: false,
      error: err.message || 'Press key failed'
    };
  }
}
