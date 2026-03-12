/**
 * MCP Tool: inputText
 * Type text into a focused element
 */

import { getUiAutomatorBridge } from '../../ui/uiAutomatorBridge.js';
import { isValidXPath } from '../../ui/selectorEngine.js';

export const inputTextTool = {
  name: 'ui_inputText',
  description: `Type text into an input field on the Android device. 

If a selector is provided, the tool will first tap on the element to focus it, then type the text.
If no selector is provided, it will type into the currently focused element.

Common XPath patterns for input fields:
- By resource ID: //node[@resource-id='com.example:id/input']
- By class (EditText): //node[@class='android.widget.EditText']
- Focused input: //node[@focused='true']`,
  inputSchema: {
    type: 'object' as const,
    properties: {
      selector: {
        type: 'string',
        description: 'XPath selector to find the input element (optional - if not provided, types into focused element)'
      },
      text: {
        type: 'string',
        description: 'The text to type'
      },
      clearFirst: {
        type: 'boolean',
        description: 'If true, clears the input field before typing (default: false)',
        default: false
      }
    },
    required: ['text']
  }
};

export interface InputTextArgs {
  selector?: string;
  text: string;
  clearFirst?: boolean;
}

export async function executeInputText(args: InputTextArgs): Promise<object> {
  const bridge = getUiAutomatorBridge();
  
  try {
    if (!args.text) {
      return {
        success: false,
        error: 'Text to type is required'
      };
    }

    // adb shell input text does not support non-ASCII characters and will throw a
    // NullPointerException on Android 16+. Reject early with a clear error.
    if (/[^\x00-\x7F]/.test(args.text)) {
      return {
        success: false,
        error: 'Non-ASCII characters (Unicode, emoji, CJK, etc.) are not supported by adb shell input. Use a clipboard-based paste approach or limit text to ASCII characters.',
        errorCode: 'NON_ASCII_INPUT'
      };
    }
    
    // If selector provided, click to focus first
    if (args.selector) {
      if (!isValidXPath(args.selector)) {
        return {
          success: false,
          error: `Invalid XPath selector: ${args.selector}`,
          hint: 'Use XPath syntax like: //node[@resource-id="com.example:id/input"]'
        };
      }
      
      const result = await bridge.inputText(args.selector, args.text);
      
      if (!result.success) {
        return {
          success: false,
          error: result.error,
          selector: args.selector
        };
      }
      
      return {
        success: true,
        message: `Typed "${args.text}" into element`,
        selector: args.selector,
        textLength: args.text.length
      };
    }
    
    // Type directly into focused element
    const result = await bridge.inputTextDirect(args.text);
    
    if (!result.success) {
      return {
        success: false,
        error: result.error
      };
    }
    
    return {
      success: true,
      message: `Typed "${args.text}" into focused element`,
      textLength: args.text.length
    };
  } catch (error: unknown) {
    const err = error as { message?: string };
    return {
      success: false,
      error: err.message || 'Input text failed'
    };
  }
}
