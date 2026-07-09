/**
 * MCP Tool: ui_getClipboard
 * Read the current content of the Android clipboard via ADB.
 */

import { getAdbClient } from '../../adb/adbClient.js';
import type { McpTool } from '../McpTool.js';

const CLIPBOARD_TEXT_RE = /text=([^\n,]+)/;

export interface GetClipboardArgs {
  /** Optional device serial when multiple devices are connected. */
  serial?: string;
}

/**
 * Implements the `ui_getClipboard` MCP tool.
 * Reads the current content of the Android clipboard via ADB shell commands.
 * Requires Android 7.0 (API 24)+ and foreground app access on Android 10+.
 */
export class GetClipboardTool implements McpTool {
  readonly name = 'ui_getClipboard';
  readonly description = `Read the current content of the Android clipboard.

Retrieves plain text from the system clipboard using ADB shell commands.
Requires Android 7.0 (API 24) or later.

IMPORTANT LIMITATION: On Android 10+ (API 29+) Google blocked clipboard access
from background processes. This tool can only read the clipboard if the target
app is currently in the foreground. If the app is in the background, the result
will be empty or return an error — this is an OS-level restriction, not a bug.
Alternative: use ui_webview evaluate with document.execCommand or navigator.clipboard
when working inside a WebView.`;
  readonly inputSchema = {
    type: 'object' as const,
    properties: {
      serial: {
        type: 'string',
        description: 'Optional device serial when multiple devices are connected',
      },
    },
    required: [],
  };

  /**
   * MCP entry point — delegates to {@link executeGetClipboard}.
   * @param args - Raw arguments from the MCP client (validated against inputSchema).
   * @returns Tool result object with `success` boolean and clipboard text/error.
   */
  async execute(args: Record<string, unknown>): Promise<object> {
    return this.executeGetClipboard(args as unknown as GetClipboardArgs);
  }

  /**
   * Performs the clipboard read on the device.
   * Uses the `content query` content provider (with a `service call` fallback) to
   * retrieve clipboard text without root access on API 24+.
   * @param args - Typed get-clipboard arguments.
   * @returns Clipboard text content, or error with Android limitation warning.
   */
  async executeGetClipboard(args: GetClipboardArgs): Promise<object> {
    const adb = getAdbClient(args.serial);

    try {
      // Use content provider to read clipboard — works without root on API 24+
      const result = await adb.shell(
        'content query --uri content://com.android.clipboard/primary 2>/dev/null || ' +
          "service call clipboard 2 2>/dev/null | awk -F'\"' '{print $2}'",
      );

      if (!result.success) {
        return {
          success: false,
          error: result.error || 'Failed to read clipboard',
          errorCode: 'SHELL_ERROR',
        };
      }

      const raw = (result.output || '').trim();

      // content query returns: Row: 0 label=NULL, text=hello world
      const contentMatch = raw.match(CLIPBOARD_TEXT_RE);
      const text = contentMatch ? contentMatch[1].trim() : raw;

      const isEmpty = !text || text === 'NULL';

      return {
        success: true,
        text: isEmpty ? '' : text,
        ...(isEmpty
          ? {
              warning:
                'Clipboard appears empty. On Android 10+ (API 29+) clipboard reading from background processes is blocked by the OS. Make sure the target app is in the foreground.',
            }
          : {}),
        androidLimitation:
          'On Android 10+ (API 29+) clipboard reading from background processes is blocked by the OS. Empty result may mean the app is not in foreground, not that the clipboard is empty.',
      };
    } catch (error) {
      return {
        success: false,
        // biome-ignore lint/nursery/noBaseToString: String() on unknown error is intentional
        error: error instanceof Error ? error.message : String(error),
        errorCode: 'UNEXPECTED_ERROR',
      };
    }
  }
}
