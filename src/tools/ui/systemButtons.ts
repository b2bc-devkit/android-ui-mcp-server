/**
 * MCP Tool: ui_systemButtons
 * Handle system navigation buttons (back, home, recent apps)
 */

import { getAdbClient } from '../../adb/adbClient.js';

// Key codes for system buttons
const KEYCODES = {
  back: 4,
  home: 3,
  recentApps: 187,
  menu: 82,
  power: 26,
  volumeUp: 24,
  volumeDown: 25,
  mute: 164,
  camera: 27,
  enter: 66,
  delete: 67,
  tab: 61
};

export const backTool = {
  name: 'ui_back',
  description: 'Press the Android Back button',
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

export const homeTool = {
  name: 'ui_home',
  description: 'Press the Android Home button',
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

export const recentAppsTool = {
  name: 'ui_recentApps',
  description: 'Open the Recent Apps (App Switcher) view',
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

export interface SystemButtonArgs {
  serial?: string;
}

export async function executeBack(args: SystemButtonArgs): Promise<object> {
  const adb = getAdbClient(args.serial);
  
  try {
    const result = await adb.keyEvent(KEYCODES.back);
    
    if (!result.success) {
      return {
        success: false,
        error: result.error || 'Failed to press back button'
      };
    }
    
    return {
      success: true,
      message: 'Back button pressed'
    };
  } catch (error: unknown) {
    const err = error as { message?: string };
    return {
      success: false,
      error: err.message || 'Failed to press back button'
    };
  }
}

export async function executeHome(args: SystemButtonArgs): Promise<object> {
  const adb = getAdbClient(args.serial);
  
  try {
    const result = await adb.keyEvent(KEYCODES.home);
    
    if (!result.success) {
      return {
        success: false,
        error: result.error || 'Failed to press home button'
      };
    }
    
    return {
      success: true,
      message: 'Home button pressed'
    };
  } catch (error: unknown) {
    const err = error as { message?: string };
    return {
      success: false,
      error: err.message || 'Failed to press home button'
    };
  }
}

export async function executeRecentApps(args: SystemButtonArgs): Promise<object> {
  const adb = getAdbClient(args.serial);
  
  try {
    const result = await adb.keyEvent(KEYCODES.recentApps);
    
    if (!result.success) {
      return {
        success: false,
        error: result.error || 'Failed to open recent apps'
      };
    }
    
    return {
      success: true,
      message: 'Recent apps opened'
    };
  } catch (error: unknown) {
    const err = error as { message?: string };
    return {
      success: false,
      error: err.message || 'Failed to open recent apps'
    };
  }
}
