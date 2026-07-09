/**
 * MCP Tool: pw_waitForNetworkIdle
 * Wait until there are no pending network requests in the WebView.
 */

import { isPlaywrightBootstrapError, PlaywrightController } from '../../playwright/controller.js';
import type { McpTool } from '../McpTool.js';

const controller = PlaywrightController.getInstance();

export interface PwWaitForNetworkIdleArgs {
  /** Maximum time to wait in milliseconds (default: 10000). */
  timeout?: number;
  /** Minimum time with no pending requests to consider idle (ms, default: 500). */
  idleTime?: number;
  /** Optional package name to explicitly target a specific WebView. */
  packageName?: string;
}

/**
 * Implements the `pw_waitForNetworkIdle` MCP tool.
 * Waits until the WebView has no pending XHR or fetch requests via the injected automation engine.
 */
export class WaitForNetworkIdleTool implements McpTool {
  readonly name = 'pw_waitForNetworkIdle';
  readonly description = `Wait until the WebView has no pending XHR or fetch requests.

Network activity is tracked via injected XHR and fetch interceptors. This waits until
there are no in-flight requests for at least idleTime milliseconds.

Useful for:
- Waiting for API calls to complete after a navigation or interaction
- Ensuring data has loaded before reading DOM content
- Synchronising tests with async network operations`;
  readonly inputSchema = {
    type: 'object' as const,
    properties: {
      timeout: {
        type: 'number',
        description: 'Maximum time to wait in milliseconds (default: 10000)',
      },
      idleTime: {
        type: 'number',
        description: 'Minimum time with no pending requests to consider idle (ms, default: 500)',
      },
      packageName: {
        type: 'string',
        description: 'Optional package name for explicit WebView selection',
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
    return this.executePwWaitForNetworkIdle(args as unknown as PwWaitForNetworkIdleArgs);
  }

  /**
   * Sends a `waitForNetworkIdle` request to the injected Playwright automation
   * engine, with inline error handling that includes bootstrap error metadata.
   * @param args - Validated arguments (timeout, idleTime, packageName).
   * @returns The engine response on success, or a structured failure result on error.
   */
  async executePwWaitForNetworkIdle(args: PwWaitForNetworkIdleArgs): Promise<object> {
    try {
      const response = await controller.request('waitForNetworkIdle', {
        timeout: args.timeout ?? 10000,
        idleTime: args.idleTime ?? 500,
        packageName: args.packageName,
      });
      return response;
    } catch (error: unknown) {
      const result: Record<string, unknown> = {
        success: false,
        // biome-ignore lint/nursery/noBaseToString: String() on unknown error is intentional
        error: error instanceof Error ? error.message : String(error),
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
}
