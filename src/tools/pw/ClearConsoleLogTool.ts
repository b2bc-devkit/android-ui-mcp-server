/**
 * MCP Tool: pw_clearConsoleLog
 * Clear the captured console log buffer for the connected WebView.
 */

import { getChromeDevToolsBridge } from '../../webview/chromeDevTools.js';
import type { McpTool } from '../McpTool.js';

export interface PwClearConsoleLogArgs {
  /** Optional package name (reserved for future use). */
  packageName?: string;
}

/**
 * Implements the `pw_clearConsoleLog` MCP tool.
 * Clears the captured console log buffer for the connected WebView via the Chrome DevTools bridge.
 */
export class ClearConsoleLogTool implements McpTool {
  readonly name = 'pw_clearConsoleLog';
  readonly description = 'Clear the captured console log buffer for the connected WebView.';
  readonly inputSchema = {
    type: 'object' as const,
    properties: {
      packageName: {
        type: 'string',
        description: 'Optional package name (reserved for future use)',
      },
    },
    required: [] as string[],
  };

  /**
   * MCP entry point — delegates to the internal execution method.
   * @param args - Raw arguments from the MCP client (validated against inputSchema).
   * @returns Tool result object with `success` boolean and data/error.
   */
  async execute(args: Record<string, unknown>): Promise<object> {
    return this.executePwClearConsoleLog(args as unknown as PwClearConsoleLogArgs);
  }

  /**
   * Clears the console log buffer on the Chrome DevTools bridge. Returns an
   * error if no WebView is currently connected.
   * @param _args - Validated arguments (packageName, currently unused).
   * @returns A result object indicating success or a connection error.
   */
  async executePwClearConsoleLog(_args: PwClearConsoleLogArgs): Promise<object> {
    const bridge = getChromeDevToolsBridge();

    if (!bridge.isConnected()) {
      return {
        success: false,
        error: 'Not connected to any WebView',
        errorCode: 'NOT_CONNECTED',
        hint: 'Use ui_webview connect or any pw_* tool to connect first.',
      };
    }

    bridge.clearConsoleLogs();

    return {
      success: true,
      message: 'Console log buffer cleared',
      packageName: bridge.getConnectedPackageName(),
    };
  }
}
