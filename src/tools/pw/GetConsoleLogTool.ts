/**
 * MCP Tool: pw_getConsoleLog
 * Retrieve console log entries captured from the WebView.
 */

import { getChromeDevToolsBridge } from '../../webview/chromeDevTools.js';
import type { McpTool } from '../McpTool.js';

export interface PwGetConsoleLogArgs {
  /** Maximum number of entries to return, most recent first (default: 100). */
  limit?: number;
  /** Filter by log level: `log`, `warn`, `error`, `info`, or `debug`. */
  level?: string;
  /** Optional package name (not used for filtering, reserved for future use). */
  packageName?: string;
}

/**
 * Implements the `pw_getConsoleLog` MCP tool.
 * Retrieves console log entries captured from the connected WebView via the Chrome DevTools Protocol.
 */
export class GetConsoleLogTool implements McpTool {
  readonly name = 'pw_getConsoleLog';
  readonly description = `Retrieve console log entries captured from the connected WebView.

Console output (console.log, console.warn, console.error, etc.) is captured via the
Chrome DevTools Protocol "Runtime.consoleAPICalled" event as soon as the WebView is
connected. You must connect first (ui_webview connect or any pw_* tool).

Use pw_clearConsoleLog to reset the buffer between test steps.`;
  readonly inputSchema = {
    type: 'object' as const,
    properties: {
      limit: {
        type: 'number',
        description: 'Maximum number of entries to return (most recent, default: 100)',
      },
      level: {
        type: 'string',
        enum: ['log', 'warn', 'error', 'info', 'debug'],
        description: 'Filter by log level (optional, returns all levels if omitted)',
      },
      packageName: {
        type: 'string',
        description: 'Optional package name (not used for filtering, reserved for future use)',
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
    return this.executePwGetConsoleLog(args as unknown as PwGetConsoleLogArgs);
  }

  /**
   * Retrieves console log entries from the Chrome DevTools bridge, applying
   * optional limit and level filtering. Returns an error if no WebView is
   * currently connected.
   * @param args - Validated arguments (limit, level, packageName).
   * @returns A result object with the filtered log entries and count.
   */
  async executePwGetConsoleLog(args: PwGetConsoleLogArgs): Promise<object> {
    const bridge = getChromeDevToolsBridge();

    if (!bridge.isConnected()) {
      return {
        success: false,
        error: 'Not connected to any WebView',
        errorCode: 'NOT_CONNECTED',
        hint: 'Use ui_webview connect or any pw_* tool to connect first.',
      };
    }

    const limit = typeof args.limit === 'number' && args.limit > 0 ? args.limit : 100;
    let logs = bridge.getConsoleLogs(limit);

    if (args.level) {
      logs = logs.filter((entry) => entry.level === args.level);
    }

    return {
      success: true,
      count: logs.length,
      logs,
      packageName: bridge.getConnectedPackageName(),
    };
  }
}
