/**
 * MCP Tool: ui_clearText
 * Clear text from an input field (native UI or WebView DOM).
 */

import { getAdbClient } from '../../adb/adbClient.js';
import { resolveSelector } from '../../ui/selectorEngine.js';
import { getUiAutomatorBridge } from '../../ui/uiAutomatorBridge.js';
import { getChromeDevToolsBridge } from '../../webview/chromeDevTools.js';
import type { McpTool } from '../McpTool.js';

export interface ClearTextArgs {
  /** Selector for the input field — plain text, @id:, @class:, @desc:, or XPath (CSS selector when webview: true). */
  selector?: string;
  /** If true, clear text in the connected WebView DOM using a CSS selector instead of native UI. */
  webview?: boolean;
  /** Optional device serial when multiple devices are connected. */
  serial?: string;
}

/**
 * Implements the `ui_clearText` MCP tool.
 * Clears text from an input field in either native UI (UIAutomator2) or WebView DOM (Chrome DevTools Protocol) mode.
 */
export class ClearTextTool implements McpTool {
  readonly name = 'ui_clearText';
  readonly description = `Clear text from an input field by selector (native UI or WebView DOM).

Native mode: resolves field by selector, clicks it, selects all text and deletes it.
If the selector does not match, the tool automatically tries to find the currently focused EditText as fallback.
WebView mode (webview: true): CSS selector — sets value to empty string via DOM and fires input/change events. Reliable for React/Angular/Vue inputs.

Selector formats (native mode):
  plain text            → match by current field value / text label
  @text:<val>           → explicit text match
  @id:<resource-id>     → match by resource-id
  @class:<className>    → match by class, e.g. @class:android.widget.EditText
  @desc:<contentDesc>   → match by content-desc
  resourceId:<id>       → alias for @id:
  className:<class>     → alias for @class:
  contentDesc:<desc>    → alias for @desc:
  //xpath               → raw XPath expression`;
  readonly inputSchema = {
    type: 'object' as const,
    properties: {
      selector: {
        type: 'string',
        description:
          'Selector: plain text (current field value), @id:resourceId, @class:android.widget.EditText, @desc:hint, resourceId:id, className:cls, contentDesc:desc, or XPath (//...). When webview: true, use a CSS selector instead.',
      },
      webview: {
        type: 'boolean',
        description: 'If true, clear text in the connected WebView DOM using a CSS selector',
      },
      serial: {
        type: 'string',
        description: 'Optional device serial to target when multiple Android devices are connected',
      },
    },
    required: [],
  };

  /**
   * MCP entry point — delegates to {@link executeClearText}.
   * @param args - Raw arguments from the MCP client (validated against inputSchema).
   * @returns Tool result object with `success` boolean and data/error.
   */
  async execute(args: Record<string, unknown>): Promise<object> {
    return this.executeClearText(args as unknown as ClearTextArgs);
  }

  /**
   * Performs the clear-text operation on the device.
   * In WebView mode, sets the DOM input value to empty via CDP evaluate.
   * In native mode, resolves the selector, clicks to focus the field, then sends
   * BACKSPACE keyevents (or CTRL+A + DEL as fallback) to delete all text.
   * Falls back to the currently focused EditText when the selector doesn't match.
   * @param args - Typed clear-text arguments.
   * @returns Clear result with confirmation, or error with hints.
   */
  // biome-ignore lint/complexity/noExcessiveCognitiveComplexity: clear-text with webview/native modes, selector fallback, and focused-element recovery
  async executeClearText(args: ClearTextArgs): Promise<object> {
    // WebView DOM mode: clear input value via CDP evaluate
    if (args.webview) {
      const bridge = getChromeDevToolsBridge();
      if (!bridge.isConnected()) {
        return {
          success: false,
          error: 'Not connected to any WebView',
          errorCode: 'NOT_CONNECTED',
          hint: 'Connect first via ui_webview connect or any pw_* tool, then retry with webview: true',
        };
      }

      const script = `(() => {
      const el = document.querySelector(${JSON.stringify(args.selector)});
      if (!el) return { ok: false, reason: 'element not found' };
      const nativeInput = Object.getOwnPropertyDescriptor(window.HTMLInputElement.prototype, 'value')
        || Object.getOwnPropertyDescriptor(window.HTMLTextAreaElement.prototype, 'value');
      if (nativeInput?.set) {
        nativeInput.set.call(el, '');
      } else {
        el.value = '';
      }
      el.dispatchEvent(new Event('input', { bubbles: true }));
      el.dispatchEvent(new Event('change', { bubbles: true }));
      return { ok: true };
    })()`;

      try {
        const result = (await bridge.evaluate(script)) as { ok?: boolean; reason?: string } | null;
        if (!result?.ok) {
          return {
            success: false,
            error: result?.reason ?? 'Element not found',
            errorCode: 'ELEMENT_NOT_FOUND',
            selector: args.selector,
            mode: 'webview',
          };
        }
        return {
          success: true,
          message: 'Text cleared',
          mode: 'webview',
          selector: args.selector,
          packageName: bridge.getConnectedPackageName(),
        };
      } catch (err: unknown) {
        const e = err as { message?: string };
        return {
          success: false,
          error: e.message ?? 'evaluate failed',
          mode: 'webview',
        };
      }
    }

    // Native UI mode
    const bridge = getUiAutomatorBridge();
    const adb = getAdbClient(args.serial);

    try {
      const focusedEditTextXPath = `//*[@focused='true' and @class='android.widget.EditText']`;

      let targetXPath: string;
      if (args.selector) {
        const resolved = resolveSelector(args.selector);
        targetXPath = resolved.xpath;
      } else {
        // No selector: target the currently focused EditText directly
        targetXPath = focusedEditTextXPath;
      }

      // Click field to focus
      let clickResult = await bridge.click(targetXPath);

      // Fallback: when selector doesn't match, try the currently focused EditText
      if (!clickResult.success && args.selector) {
        const focusedElements = await bridge.findByXPath(focusedEditTextXPath);
        if (focusedElements.length > 0) {
          clickResult = await bridge.click(focusedEditTextXPath);
          targetXPath = focusedEditTextXPath;
        }
      }

      if (!clickResult.success) {
        return {
          success: false,
          error: args.selector
            ? `Cannot find input field matching: "${args.selector}". No focused EditText found either.`
            : 'No focused EditText found. Provide a selector or focus an input field first.',
          errorCode: 'ELEMENT_NOT_FOUND',
          hint: [
            'Supported selector formats:',
            '  plain text          → current text value of the field',
            '  @text:<value>       → match by text',
            '  @id:<resource-id>   → match by resource-id',
            '  @class:android.widget.EditText → match any EditText',
            '  className:android.widget.EditText',
            '  resourceId:com.example:id/myField',
            '  //xpath             → raw XPath',
          ].join('\n'),
        };
      }

      await new Promise((resolve) => setTimeout(resolve, 150));

      // Read current text length from the element so we can delete all chars at once
      bridge.clearCache();
      const elemsBefore = await bridge.findByXPath(targetXPath);
      const currentText = elemsBefore.length > 0 ? (elemsBefore[0].node.text ?? '') : '';
      const charCount = currentText.length;

      if (charCount > 0) {
        // Move cursor to end of text
        await adb.shell('input keyevent 123'); // KEYCODE_MOVE_END
        await new Promise((resolve) => setTimeout(resolve, 100));

        // Send all BACKSPACE (KEYCODE_DEL = 67) events in a single adb command.
        // "input keyevent 67 67 67..." sends multiple events in one round trip.
        const delSequence = Array(charCount).fill(67).join(' ');
        await adb.shell(`input keyevent ${delSequence}`);
      } else {
        // UIAutomator could not read the text length (e.g. password fields, custom inputs).
        // Fall back to CTRL+A (select all) + DEL which works regardless of text length.
        // meta-state 0x1000 = META_CTRL_ON, keycode 29 = KEYCODE_A
        await adb.shell('input keyevent --meta-state 4096 29'); // CTRL+A (select all)
        await new Promise((resolve) => setTimeout(resolve, 100));
        await adb.shell('input keyevent 67'); // KEYCODE_DEL
      }

      await new Promise((resolve) => setTimeout(resolve, 100));

      bridge.clearCache();
      const elemsAfter = await bridge.findByXPath(targetXPath);
      const remainingText = elemsAfter.length > 0 ? (elemsAfter[0].node.text ?? '') : '';

      if (remainingText !== '') {
        // Final fallback: select all via CTRL+A + delete, in case the counted approach missed chars
        await adb.shell('input keyevent --meta-state 4096 29'); // CTRL+A
        await new Promise((resolve) => setTimeout(resolve, 100));
        await adb.shell('input keyevent 67'); // DEL
        await new Promise((resolve) => setTimeout(resolve, 100));

        bridge.clearCache();
        const elemsRetry = await bridge.findByXPath(targetXPath);
        const retryText = elemsRetry.length > 0 ? (elemsRetry[0].node.text ?? '') : '';

        if (retryText !== '') {
          return {
            success: false,
            error: `Clear failed: field still contains "${retryText}"`,
            remainingText: retryText,
            hint: 'Try ui_clearText with webview: true if this is a WebView input, or use a different selector format.',
            serial: args.serial,
          };
        }
      }

      return {
        success: true,
        message: 'Text cleared from input field',
        serial: args.serial,
      };
    } catch (error: unknown) {
      const err = error as { message?: string };
      return {
        success: false,
        error: err.message || 'Failed to clear text',
      };
    }
  }
}
