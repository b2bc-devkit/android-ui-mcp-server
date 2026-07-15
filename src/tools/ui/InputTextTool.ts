/**
 * MCP Tool: inputText
 * Type text into a focused element
 */

import { getAdbClient } from '../../adb/adbClient.js';
import { isValidXPath } from '../../ui/selectorEngine.js';
import { getUiAutomatorBridge } from '../../ui/uiAutomatorBridge.js';
import type { McpTool } from '../McpTool.js';

const NON_ASCII_RE = /[\u0080-\uFFFF]/;

export interface InputTextArgs {
  /** XPath selector to find the input element. If omitted, types into the currently focused element. */
  selector?: string;
  /** The text to type into the input field. */
  text: string;
  /** If true, clears the input field before typing (default: false). */
  clearFirst?: boolean;
}

/**
 * Type Unicode (non-ASCII) text by trying two clipboard-based strategies:
 *   1. ADB Keyboard broadcast (`am broadcast -a ADB_INPUT_TEXT`) — works when ADB Keyboard APK
 *      is installed on the device.
 *   2. `cmd clipboard set-primary` + KEYCODE_PASTE (279) — works on Android 7+ without extra APK,
 *      but replaces the current clipboard content.
 */
/**
 * Clear the currently focused field by selecting all (Ctrl+A) and deleting.
 * Works on Android 6+ where Ctrl+A maps to "select all" in text fields.
 */
async function clearFocusedField(adb: ReturnType<typeof getAdbClient>): Promise<void> {
  await adb.keyEvent('--ctrl 29'); // Ctrl+A = select all
  await new Promise((resolve) => setTimeout(resolve, 100));
  await adb.keyEvent(67); // KEYCODE_DEL
  await new Promise((resolve) => setTimeout(resolve, 100));
}

async function inputUnicode(adb: ReturnType<typeof getAdbClient>, text: string): Promise<object> {
  // Escape single quotes for shell command
  const shellEscape = (s: string) => s.replace(/'/g, "'\\''");

  // Strategy 1: ADB Keyboard broadcast
  const broadcastResult = await adb.shell(
    `am broadcast -a ADB_INPUT_TEXT --es text '${shellEscape(text)}'`,
  );
  // ADB Keyboard responds with "result=-1" when it successfully handled the intent
  if (broadcastResult.success && broadcastResult.output?.includes('result=-1')) {
    return {
      success: true,
      message: `Typed "${text}" via ADB Keyboard broadcast`,
      method: 'adb-keyboard',
      textLength: text.length,
    };
  }

  // Strategy 2: cmd clipboard set-primary + KEYCODE_PASTE (Android 7+)
  const clipResult = await adb.shell(`cmd clipboard set-primary '${shellEscape(text)}'`);
  if (clipResult.success) {
    await new Promise((resolve) => setTimeout(resolve, 150));
    const pasteResult = await adb.shell('input keyevent 279'); // KEYCODE_PASTE
    if (pasteResult.success) {
      return {
        success: true,
        message: `Typed "${text}" via clipboard paste`,
        method: 'clipboard-paste',
        textLength: text.length,
      };
    }
  }

  // Both strategies failed
  return {
    success: false,
    error:
      'Non-ASCII text input failed. Install "ADB Keyboard" APK for reliable Unicode input, or set the text via clipboard manually and use ui_pressKey with key "paste".',
    errorCode: 'NON_ASCII_INPUT',
    hint: 'ADB Keyboard: https://github.com/senzhk/ADBKeyBoard',
  };
}

/**
 * Implements the `ui_inputText` MCP tool.
 * Types text into an input field on the Android device, optionally focusing an element first.
 */
export class InputTextTool implements McpTool {
  readonly name = 'ui_inputText';
  readonly description = `Type text into an input field on the Android device. 

If a selector is provided, the tool will first tap on the element to focus it, then type the text.
If no selector is provided, it will type into the currently focused element.

Common XPath patterns for input fields:
- By resource ID: //node[@resource-id='com.example:id/input']
- By class (EditText): //node[@class='android.widget.EditText']
- Focused input: //node[@focused='true']`;
  readonly inputSchema = {
    type: 'object' as const,
    properties: {
      selector: {
        type: 'string',
        description:
          'XPath selector to find the input element (optional - if not provided, types into focused element)',
      },
      text: {
        type: 'string',
        description: 'The text to type',
      },
      clearFirst: {
        type: 'boolean',
        description: 'If true, clears the input field before typing (default: false)',
        default: false,
      },
    },
    required: ['text'],
  };

  /**
   * MCP entry point — delegates to {@link executeInputText}.
   * @param args - Raw arguments from the MCP client (validated against inputSchema).
   * @returns Tool result object with `success` boolean and data/error.
   */
  async execute(args: Record<string, unknown>): Promise<object> {
    return this.executeInputText(args as unknown as InputTextArgs);
  }

  /**
   * Types text into an input field on the device.
   * Handles both ASCII (via `adb shell input text`) and non-ASCII text (via clipboard-based injection).
   * @param args - Typed input-text arguments.
   * @returns Input result or error.
   */
  async executeInputText(args: InputTextArgs): Promise<object> {
    const bridge = getUiAutomatorBridge();
    const adb = getAdbClient();

    try {
      if (!args.text) {
        return {
          success: false,
          error: 'Text to type is required',
        };
      }

      // Non-ASCII characters are not supported by `adb shell input text`.
      // Try clipboard-based injection as a fallback:
      //   1. ADB Keyboard broadcast (works if ADB Keyboard APK is installed)
      //   2. `cmd clipboard set-primary` + KEYCODE_PASTE (Android 7+ without extra APK)
      if (NON_ASCII_RE.test(args.text)) {
        // If selector provided, focus the element first
        if (args.selector) {
          if (!isValidXPath(args.selector)) {
            return {
              success: false,
              error: `Invalid XPath selector: ${args.selector}`,
              hint: 'Use XPath syntax like: //node[@resource-id="com.example:id/input"]',
            };
          }
          const clickResult = await bridge.click(args.selector);
          if (!clickResult.success) {
            return {
              success: false,
              error: `Failed to focus element: ${clickResult.error}`,
              selector: args.selector,
            };
          }
          await new Promise((resolve) => setTimeout(resolve, 300));
        }

        if (args.clearFirst) {
          await clearFocusedField(adb);
        }

        return await inputUnicode(adb, args.text);
      }

      // If selector provided, click to focus first
      if (args.selector) {
        if (!isValidXPath(args.selector)) {
          return {
            success: false,
            error: `Invalid XPath selector: ${args.selector}`,
            hint: 'Use XPath syntax like: //node[@resource-id="com.example:id/input"]',
          };
        }

        // Focus the element
        const clickResult = await bridge.click(args.selector);
        if (!clickResult.success) {
          return {
            success: false,
            error: `Failed to focus element: ${clickResult.error}`,
            selector: args.selector,
          };
        }
        await new Promise((resolve) => setTimeout(resolve, 300));

        if (args.clearFirst) {
          await clearFocusedField(adb);
        }

        const result = await bridge.inputTextDirect(args.text);

        if (!result.success) {
          return {
            success: false,
            error: result.error,
            selector: args.selector,
          };
        }

        return {
          success: true,
          message: `Typed "${args.text}" into element`,
          selector: args.selector,
          textLength: args.text.length,
        };
      }

      // Type directly into focused element
      if (args.clearFirst) {
        await clearFocusedField(adb);
      }

      const result = await bridge.inputTextDirect(args.text);

      if (!result.success) {
        return {
          success: false,
          error: result.error,
        };
      }

      return {
        success: true,
        message: `Typed "${args.text}" into focused element`,
        textLength: args.text.length,
      };
    } catch (error: unknown) {
      const err = error as { message?: string };
      return {
        success: false,
        error: err.message || 'Input text failed',
      };
    }
  }
}
