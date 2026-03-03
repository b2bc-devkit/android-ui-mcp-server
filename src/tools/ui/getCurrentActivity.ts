/**
 * MCP Tool: ui_getCurrentActivity
 * Get the name of the current foreground activity
 */

import { getAdbClient } from '../../adb/adbClient.js';

export const getCurrentActivityTool = {
  name: 'ui_getCurrentActivity',
  description: `Get the current foreground activity name.

Returns:
- Package name
- Activity name
- Full component name

Useful for:
- Understanding which screen the app is on
- Navigation verification
- Detecting errors or unexpected screens`,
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

export interface GetCurrentActivityArgs {
  serial?: string;
}

export async function executeGetCurrentActivity(args: GetCurrentActivityArgs): Promise<object> {
  const adb = getAdbClient(args.serial);
  
  try {
    // Get the focused activity using dumpsys
    const result = await adb.shell('dumpsys activity activities | grep mResumedActivity');
    
    if (!result.success || !result.output) {
      // Try alternative method
      const altResult = await adb.shell('dumpsys window | grep mCurrentFocus');
      
      if (!altResult.success || !altResult.output) {
        return {
          success: false,
          error: 'Could not determine current activity'
        };
      }
      
      // Parse mCurrentFocus output
      const focusMatch = altResult.output.match(/Window\{[^}]+ ([^\s}]+)\}/);
      if (focusMatch) {
        const componentName = focusMatch[1];
        const parts = componentName.split('/');
        
        return {
          success: true,
          packageName: parts[0] || componentName,
          activityName: parts[1] || '',
          componentName,
          serial: args.serial
        };
      }
      
      return {
        success: false,
        error: 'Could not parse current focus'
      };
    }
    
    // Parse mResumedActivity output
    // Format: mResumedActivity: ActivityRecord{xxx u0 com.example/.MainActivity t123}
    const match = result.output.match(/ActivityRecord\{[^}]+ u\d+ ([^\s}]+)/);
    
    if (!match) {
      return {
        success: false,
        error: 'Could not parse activity information'
      };
    }
    
    const componentName = match[1];
    const parts = componentName.split('/');
    const packageName = parts[0];
    let activityName = parts[1] || '';
    
    // Handle shorthand notation (e.g., .MainActivity)
    if (activityName.startsWith('.')) {
      activityName = packageName + activityName;
    }
    
    return {
      success: true,
      packageName,
      activityName,
      componentName,
      serial: args.serial
    };
  } catch (error: unknown) {
    const err = error as { message?: string };
    return {
      success: false,
      error: err.message || 'Failed to get current activity'
    };
  }
}
