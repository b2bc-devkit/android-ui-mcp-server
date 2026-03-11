/**
 * MCP Tools: ui_getClipboard / ui_setClipboard
 * Read and write Android clipboard content via ADB.
 */

import { getAdbClient } from '../../adb/adbClient.js';

export const getClipboardTool = {
  name: 'ui_getClipboard',
  description: `Read the current content of the Android clipboard.

Retrieves plain text from the system clipboard using ADB shell commands.
Requires Android 7.0 (API 24) or later.

IMPORTANT LIMITATION: On Android 10+ (API 29+) Google blocked clipboard access
from background processes. This tool can only read the clipboard if the target
app is currently in the foreground. If the app is in the background, the result
will be empty or return an error — this is an OS-level restriction, not a bug.
Alternative: use ui_webview evaluate with document.execCommand or navigator.clipboard
when working inside a WebView.`,
  inputSchema: {
    type: 'object' as const,
    properties: {
      serial: {
        type: 'string',
        description: 'Optional device serial when multiple devices are connected'
      }
    },
    required: []
  }
};

export interface GetClipboardArgs {
  serial?: string;
}

export const setClipboardTool = {
  name: 'ui_setClipboard',
  description: `Set the Android clipboard content to a given text value.

Places the specified text on the system clipboard using ADB shell commands.
Requires Android 7.0 (API 24) or later.`,
  inputSchema: {
    type: 'object' as const,
    properties: {
      text: {
        type: 'string',
        description: 'Text to write to the clipboard'
      },
      serial: {
        type: 'string',
        description: 'Optional device serial when multiple devices are connected'
      }
    },
    required: ['text']
  }
};

export interface SetClipboardArgs {
  text: string;
  serial?: string;
}

export async function executeGetClipboard(args: GetClipboardArgs): Promise<object> {
  const adb = getAdbClient(args.serial);

  try {
    // Use content provider to read clipboard — works without root on API 24+
    const result = await adb.shell(
      'content query --uri content://com.android.clipboard/primary 2>/dev/null || ' +
      'service call clipboard 2 2>/dev/null | awk -F\'"\' \'{print $2}\''
    );

    if (!result.success) {
      return {
        success: false,
        error: result.error || 'Failed to read clipboard',
        errorCode: 'SHELL_ERROR'
      };
    }

    const raw = (result.output || '').trim();

    // content query returns: Row: 0 label=NULL, text=hello world
    const contentMatch = raw.match(/text=([^\n,]+)/);
    const text = contentMatch ? contentMatch[1].trim() : raw;

    const isEmpty = !text || text === 'NULL';

    return {
      success: true,
      text: isEmpty ? '' : text,
      ...(isEmpty ? {
        warning: 'Clipboard appears empty. On Android 10+ (API 29+) clipboard reading from background processes is blocked by the OS. Make sure the target app is in the foreground.'
      } : {}),
      androidLimitation: 'On Android 10+ (API 29+) clipboard reading from background processes is blocked by the OS. Empty result may mean the app is not in foreground, not that the clipboard is empty.'
    };
  } catch (error) {
    return {
      success: false,
      error: error instanceof Error ? error.message : String(error),
      errorCode: 'UNEXPECTED_ERROR'
    };
  }
}

export async function executeSetClipboard(args: SetClipboardArgs): Promise<object> {
  const adb = getAdbClient(args.serial);

  // Escape the text for shell safety — replace single quotes
  const escaped = args.text
    .replace(/\\/g, '\\\\')
    .replace(/'/g, "'\\''");

  try {
    // Use am broadcast with INTENT_EXTRA_TEXT to set clipboard on API 29+
    // Fall back to content insert on older devices
    const cmd = `am broadcast -a clipper.set -e text '${escaped}' 2>/dev/null; ` +
      `content insert --uri content://com.android.clipboard/primary ` +
      `--bind label:s:MCP --bind text:s:'${escaped}' 2>/dev/null; ` +
      `echo done`;

    const result = await adb.shell(cmd);

    if (!result.success) {
      return {
        success: false,
        error: result.error || 'Failed to set clipboard',
        errorCode: 'SHELL_ERROR'
      };
    }

    return {
      success: true,
      message: 'Clipboard set',
      text: args.text
    };
  } catch (error) {
    return {
      success: false,
      error: error instanceof Error ? error.message : String(error),
      errorCode: 'UNEXPECTED_ERROR'
    };
  }
}
