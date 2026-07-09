/**
 * MCP Tool: pw_health_check
 * Check WebView and page responsiveness health.
 */

import { PlaywrightController } from '../../playwright/controller.js';
import type { McpTool } from '../McpTool.js';

const controller = PlaywrightController.getInstance();

export interface PwHealthCheckArgs {
  /** Optional package name to explicitly target a specific WebView. */
  packageName?: string;
  /** RPC timeout in milliseconds (default: 30000). */
  timeoutMs?: number;
}

/**
 * Implements the `pw_health_check` MCP tool.
 * Checks WebView and page responsiveness by evaluating a lightweight health probe via the injected automation engine.
 */
export class HealthCheckTool implements McpTool {
  readonly name = 'pw_health_check';
  readonly description = 'Check WebView and page responsiveness health.';
  readonly inputSchema = {
    type: 'object' as const,
    properties: {
      packageName: {
        type: 'string',
        description: 'Optional package name for explicit WebView selection.',
      },
      timeoutMs: { type: 'number', description: 'RPC timeout in milliseconds (default: 30000).' },
    },
    required: [] as string[],
  };

  /**
   * MCP entry point — delegates to the internal execution method.
   * @param args - Raw arguments from the MCP client (validated against inputSchema).
   * @returns Tool result object with `success` boolean and data/error.
   */
  async execute(args: Record<string, unknown>): Promise<object> {
    return this.executePwHealthCheck(args as unknown as PwHealthCheckArgs);
  }

  /**
   * Evaluates a health probe expression in the WebView that checks page
   * loaded state, React presence, DOM readiness, title, and URL. Measures
   * round-trip response time.
   * @param args - Validated arguments (packageName, timeoutMs).
   * @returns A result object with health indicators and `lastResponseMs`.
   */
  async executePwHealthCheck(args: PwHealthCheckArgs): Promise<object> {
    const startedAt = Date.now();
    const expression = `(() => ({
    pageLoaded: !!document && !!document.body,
    hasReact: !!window.__REACT_DEVTOOLS_GLOBAL_HOOK__ || !!document.querySelector('[data-reactroot], #root'),
    domReady: document.readyState === 'interactive' || document.readyState === 'complete',
    title: document.title || '',
    url: location.href || ''
  }))()`;

    try {
      const response = await controller.request(
        'evaluate',
        { expression, packageName: args.packageName },
        args.timeoutMs,
      );
      const rec = response as unknown as Record<string, unknown>;
      const result = (rec.result as Record<string, unknown> | undefined)?.value as
        | Record<string, unknown>
        | undefined;
      return {
        success: true,
        pageLoaded: !!result?.pageLoaded,
        hasReact: !!result?.hasReact,
        domReady: !!result?.domReady,
        lastResponseMs: Date.now() - startedAt,
        title: result?.title,
        url: result?.url,
      };
    } catch (error: unknown) {
      return {
        success: false,
        pageLoaded: false,
        hasReact: false,
        domReady: false,
        lastResponseMs: Date.now() - startedAt,
        error: error instanceof Error ? error.message : 'pw_health_check failed',
      };
    }
  }
}
