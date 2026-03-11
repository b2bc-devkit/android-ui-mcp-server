/**
 * MCP Tool: pw_getConsoleLog
 * Retrieve console log entries captured from the WebView.
 */

import { getChromeDevToolsBridge } from '../../webview/chromeDevTools.js';

export const pwGetConsoleLogTool = {
  name: 'pw_getConsoleLog',
  description: `Retrieve console log entries captured from the connected WebView.

Console output (console.log, console.warn, console.error, etc.) is captured via the
Chrome DevTools Protocol "Runtime.consoleAPICalled" event as soon as the WebView is
connected. You must connect first (ui_webview connect or any pw_* tool).

Use pw_clearConsoleLog to reset the buffer between test steps.`,
  inputSchema: {
    type: 'object' as const,
    properties: {
      limit: {
        type: 'number',
        description: 'Maximum number of entries to return (most recent, default: 100)'
      },
      level: {
        type: 'string',
        enum: ['log', 'warn', 'error', 'info', 'debug'],
        description: 'Filter by log level (optional, returns all levels if omitted)'
      },
      packageName: {
        type: 'string',
        description: 'Optional package name (not used for filtering, reserved for future use)'
      }
    },
    required: []
  }
};

export interface PwGetConsoleLogArgs {
  limit?: number;
  level?: string;
  packageName?: string;
}

export const pwClearConsoleLogTool = {
  name: 'pw_clearConsoleLog',
  description: 'Clear the captured console log buffer for the connected WebView.',
  inputSchema: {
    type: 'object' as const,
    properties: {
      packageName: {
        type: 'string',
        description: 'Optional package name (reserved for future use)'
      }
    },
    required: []
  }
};

export interface PwClearConsoleLogArgs {
  packageName?: string;
}

export async function executePwGetConsoleLog(args: PwGetConsoleLogArgs): Promise<object> {
  const bridge = getChromeDevToolsBridge();

  if (!bridge.isConnected()) {
    return {
      success: false,
      error: 'Not connected to any WebView',
      errorCode: 'NOT_CONNECTED',
      hint: 'Use ui_webview connect or any pw_* tool to connect first.'
    };
  }

  const limit = typeof args.limit === 'number' && args.limit > 0 ? args.limit : 100;
  let logs = bridge.getConsoleLogs(limit);

  if (args.level) {
    logs = logs.filter(entry => entry.level === args.level);
  }

  return {
    success: true,
    count: logs.length,
    logs,
    packageName: bridge.getConnectedPackageName()
  };
}

export async function executePwClearConsoleLog(_args: PwClearConsoleLogArgs): Promise<object> {
  const bridge = getChromeDevToolsBridge();

  if (!bridge.isConnected()) {
    return {
      success: false,
      error: 'Not connected to any WebView',
      errorCode: 'NOT_CONNECTED',
      hint: 'Use ui_webview connect or any pw_* tool to connect first.'
    };
  }

  bridge.clearConsoleLogs();

  return {
    success: true,
    message: 'Console log buffer cleared',
    packageName: bridge.getConnectedPackageName()
  };
}
