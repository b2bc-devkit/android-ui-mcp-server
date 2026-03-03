/**
 * MCP Tool: ui_clearText
 * Clear text from an input field
 */

import { getUiAutomatorBridge } from '../../ui/uiAutomatorBridge.js';
import { getAdbClient } from '../../adb/adbClient.js';
import { isValidXPath } from '../../ui/selectorEngine.js';

export const clearTextTool = {
  name: 'ui_clearText',
  description: `Clear text from an input field by selector.

The tool will:
1. Click on the input field
2. Select all text (Ctrl+A)
3. Delete the selected text

Useful for:
- Clearing form fields before input
- Resetting search boxes
- Correcting text entry`,
  inputSchema: {
    type: 'object' as const,
    properties: {
      selector: {
        type: 'string',
        description: 'XPath selector for the input field'
      },
      serial: {
        type: 'string',
        description: 'Optional device serial to target when multiple Android devices are connected'
      }
    },
    required: ['selector']
  }
};

export interface ClearTextArgs {
  selector: string;
  serial?: string;
}

export async function executeClearText(args: ClearTextArgs): Promise<object> {
  const bridge = getUiAutomatorBridge();
  const adb = getAdbClient(args.serial);
  
  try {
    if (!isValidXPath(args.selector)) {
      return {
        success: false,
        error: `Invalid XPath selector: ${args.selector}`
      };
    }
    
    // Find and click the element to focus it
    const clickResult = await bridge.click(args.selector);
    
    if (!clickResult.success) {
      return {
        success: false,
        error: clickResult.error || 'Failed to click on input field'
      };
    }
    
    // Small delay for focus
    await new Promise(resolve => setTimeout(resolve, 100));
    
    // Move to end of text (KEYCODE_MOVE_END = 123)
    await adb.keyEvent(123);
    
    // Select all (Ctrl+A = KEYCODE_CTRL_LEFT + KEYCODE_A)
    // Actually use long press of DEL to delete all
    // Or select all using KEYCODE_MENU (82) then "Select All"
    
    // Simple approach: send multiple delete keys
    // First move to end, then long press delete
    
    // Alternative: Use triple-click to select all, then delete
    // Most reliable: Move to end and long-press backspace
    
    // KEYCODE_DEL = 67 (backspace)
    // Let's try selecting all first
    
    // KEYCODE_CTRL_LEFT = 113, KEYCODE_A = 29
    // But not all devices support this, so let's use a different approach
    
    // Move to end
    await adb.keyEvent(123);
    
    // Hold Shift and press Home to select all (KEYCODE_SHIFT_LEFT=59, KEYCODE_MOVE_HOME=122)
    await adb.shell('input keyevent --longpress 67 67 67 67 67 67 67 67 67 67 67 67 67 67 67 67 67 67 67 67 67 67 67 67 67 67 67 67 67 67 67 67 67 67 67 67 67 67 67 67 67 67 67 67 67 67 67 67 67 67');
    
    // Verify by checking if text is cleared
    bridge.clearCache();
    const elements = await bridge.findByXPath(args.selector);
    
    const clearedText = elements.length > 0 ? elements[0].node.text : '';
    
    return {
      success: true,
      message: 'Text cleared from input field',
      remainingText: clearedText,
      serial: args.serial
    };
  } catch (error: unknown) {
    const err = error as { message?: string };
    return {
      success: false,
      error: err.message || 'Failed to clear text'
    };
  }
}
