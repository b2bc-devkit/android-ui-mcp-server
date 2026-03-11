/**
 * MCP Tool: ui_clearText
 * Clear text from an input field (native UI or WebView DOM).
 */

import { getUiAutomatorBridge } from '../../ui/uiAutomatorBridge.js';
import { getAdbClient } from '../../adb/adbClient.js';
import { isValidXPath } from '../../ui/selectorEngine.js';
import { getChromeDevToolsBridge } from '../../webview/chromeDevTools.js';

export const clearTextTool = {
  name: 'ui_clearText',
  description: `Clear text from an input field by selector (native UI or WebView DOM).

Native mode: XPath selector — clicks the field, selects all, deletes.
WebView mode (webview: true): CSS selector — sets value to empty string via DOM and fires input/change events. Reliable for React/Angular/Vue inputs.`,
  inputSchema: {
    type: 'object' as const,
    properties: {
      selector: {
        type: 'string',
        description: 'XPath selector (native mode) or CSS selector (webview mode) for the input field'
      },
      webview: {
        type: 'boolean',
        description: 'If true, clear text in the connected WebView DOM using a CSS selector'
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
  webview?: boolean;
  serial?: string;
}

export async function executeClearText(args: ClearTextArgs): Promise<object> {
  // WebView DOM mode: clear input value via CDP evaluate
  if (args.webview) {
    const bridge = getChromeDevToolsBridge();
    if (!bridge.isConnected()) {
      return {
        success: false,
        error: 'Not connected to any WebView',
        errorCode: 'NOT_CONNECTED',
        hint: 'Connect first via ui_webview connect or any pw_* tool, then retry with webview: true'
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
      const result = await bridge.evaluate(script) as { ok?: boolean; reason?: string } | null;
      if (!result || !result.ok) {
        return {
          success: false,
          error: result?.reason ?? 'Element not found',
          errorCode: 'ELEMENT_NOT_FOUND',
          selector: args.selector,
          mode: 'webview'
        };
      }
      return {
        success: true,
        message: 'Text cleared',
        mode: 'webview',
        selector: args.selector,
        packageName: bridge.getConnectedPackageName()
      };
    } catch (err: unknown) {
      const e = err as { message?: string };
      return {
        success: false,
        error: e.message ?? 'evaluate failed',
        mode: 'webview'
      };
    }
  }

  // Native UI mode
  const bridge = getUiAutomatorBridge();
  const adb = getAdbClient(args.serial);

  try {
    if (!isValidXPath(args.selector)) {
      return {
        success: false,
        error: `Invalid XPath selector: ${args.selector}`
      };
    }

    // Click field to focus
    const clickResult = await bridge.click(args.selector);
    if (!clickResult.success) {
      return {
        success: false,
        error: clickResult.error || 'Failed to click input field'
      };
    }

    await new Promise(resolve => setTimeout(resolve, 150));

    // Select all text (KEYCODE_CTRL_LEFT=113 + KEYCODE_A=29), then delete
    await adb.shell('input keyevent 122');        // MOVE_HOME
    await adb.shell('input keyevent --longpress 122'); // select to home
    await adb.shell('input keyevent 123');        // MOVE_END (with shift held — select all)
    // Use CTRL+A then DEL — most reliable cross-device approach
    await adb.shell('input keyevent 277');         // KEYCODE_CTRL_A (API 11+)
    await adb.keyEvent(67);                        // KEYCODE_DEL

    await new Promise(resolve => setTimeout(resolve, 100));

    bridge.clearCache();
    const elements = await bridge.findByXPath(args.selector);
    const remainingText = elements.length > 0 ? (elements[0].node.text ?? '') : '';

    return {
      success: true,
      message: 'Text cleared from input field',
      remainingText,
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
