/**
 * MCP Tool: pw_waitForNetworkIdle
 * Wait until there are no pending network requests in the WebView.
 */

import { PlaywrightController, isPlaywrightBootstrapError } from '../../playwright/controller.js';

const controller = PlaywrightController.getInstance();

export const pwWaitForNetworkIdleTool = {
  name: 'pw_waitForNetworkIdle',
  description: `Wait until the WebView has no pending XHR or fetch requests.

Network activity is tracked via injected XHR and fetch interceptors. This waits until
there are no in-flight requests for at least idleTime milliseconds.

Useful for:
- Waiting for API calls to complete after a navigation or interaction
- Ensuring data has loaded before reading DOM content
- Synchronising tests with async network operations`,
  inputSchema: {
    type: 'object' as const,
    properties: {
      timeout: {
        type: 'number',
        description: 'Maximum time to wait in milliseconds (default: 10000)'
      },
      idleTime: {
        type: 'number',
        description: 'Minimum time with no pending requests to consider idle (ms, default: 500)'
      },
      packageName: {
        type: 'string',
        description: 'Optional package name for explicit WebView selection'
      }
    },
    required: []
  }
};

export interface PwWaitForNetworkIdleArgs {
  timeout?: number;
  idleTime?: number;
  packageName?: string;
}

export async function executePwWaitForNetworkIdle(args: PwWaitForNetworkIdleArgs): Promise<object> {
  try {
    const response = await controller.request('waitForNetworkIdle', {
      timeout: args.timeout ?? 10000,
      idleTime: args.idleTime ?? 500,
      packageName: args.packageName
    });
    return response;
  } catch (error: unknown) {
    const result: Record<string, unknown> = {
      success: false,
      error: error instanceof Error ? error.message : String(error)
    };

    if (isPlaywrightBootstrapError(error)) {
      result.code = error.code;
      result.hint = 'Ensure a WebView with content is visible and connected first.';
      if (error.availablePackages.length > 0) {
        result.availablePackages = error.availablePackages;
      }
    }

    if (args.packageName) result.packageName = args.packageName;
    return result;
  }
}
