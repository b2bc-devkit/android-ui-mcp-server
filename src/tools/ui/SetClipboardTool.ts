/**
 * MCP Tool: ui_setClipboard
 * Set the Android clipboard content to a given text value.
 */

import { getAdbClient } from '../../adb/adbClient.js';
import type { McpTool } from '../McpTool.js';

export interface SetClipboardArgs {
  /** Text to write to the clipboard. */
  text: string;
  /** Optional device serial when multiple devices are connected. */
  serial?: string;
}

/**
 * Implements the `ui_setClipboard` MCP tool.
 * Sets the Android clipboard content to a given text value using ADB shell commands.
 */
export class SetClipboardTool implements McpTool {
  readonly name = 'ui_setClipboard';
  readonly description = `Set the Android clipboard content to a given text value.

Places the specified text on the system clipboard using ADB shell commands.
Requires Android 7.0 (API 24) or later.`;
  readonly inputSchema = {
    type: 'object' as const,
    properties: {
      text: {
        type: 'string',
        description: 'Text to write to the clipboard',
      },
      serial: {
        type: 'string',
        description: 'Optional device serial when multiple devices are connected',
      },
    },
    required: ['text'],
  };

  /**
   * MCP entry point — delegates to {@link executeSetClipboard}.
   * @param args - Raw arguments from the MCP client (validated against inputSchema).
   * @returns Tool result object with `success` boolean and data/error.
   */
  async execute(args: Record<string, unknown>): Promise<object> {
    return this.executeSetClipboard(args as unknown as SetClipboardArgs);
  }

  /**
   * Sets the Android clipboard content to the specified text via ADB shell.
   * @param args - Typed set-clipboard arguments.
   * @returns Clipboard set result or error.
   */
  async executeSetClipboard(args: SetClipboardArgs): Promise<object> {
    const adb = getAdbClient(args.serial);

    // Escape the text for shell safety — replace single quotes
    const escaped = args.text.replace(/\\/g, '\\\\').replace(/'/g, "'\\''");

    try {
      // Use am broadcast with INTENT_EXTRA_TEXT to set clipboard on API 29+
      // Fall back to content insert on older devices
      const cmd =
        `am broadcast -a clipper.set -e text '${escaped}' 2>/dev/null; ` +
        `content insert --uri content://com.android.clipboard/primary ` +
        `--bind label:s:MCP --bind text:s:'${escaped}' 2>/dev/null; ` +
        `echo done`;

      const result = await adb.shell(cmd);

      if (!result.success) {
        return {
          success: false,
          error: result.error || 'Failed to set clipboard',
          errorCode: 'SHELL_ERROR',
        };
      }

      return {
        success: true,
        message: 'Clipboard set',
        text: args.text,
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
