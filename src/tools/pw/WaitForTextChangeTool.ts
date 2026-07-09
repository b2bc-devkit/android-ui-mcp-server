/**
 * MCP Tool: pw_wait_for_text_change
 * Wait until element text matches contains/notContains conditions.
 */

import { PlaywrightController } from '../../playwright/controller.js';
import type { McpTool } from '../McpTool.js';

const controller = PlaywrightController.getInstance();

export interface PwWaitForTextChangeArgs {
  /** Target selector to observe text from (default: `body`). */
  selector?: string;
  /** Wait until the element text includes this string. */
  containsText?: string;
  /** Wait until the element text no longer includes this string. */
  notContainsText?: string;
  /** Maximum waiting time in milliseconds. */
  timeoutMs: number;
  /** Polling interval in milliseconds (default: 3000). */
  pollIntervalMs?: number;
  /** Optional package name to explicitly target a specific WebView. */
  packageName?: string;
}

/**
 * Implements the `pw_wait_for_text_change` MCP tool.
 * Polls an element's text content in a WebView until `containsText`/`notContainsText` conditions are met or `timeoutMs` is reached.
 */
export class WaitForTextChangeTool implements McpTool {
  readonly name = 'pw_wait_for_text_change';
  readonly description = 'Wait until element text matches contains/notContains conditions.';
  readonly inputSchema = {
    type: 'object' as const,
    properties: {
      selector: {
        type: 'string',
        description: 'Target selector to observe text from (default: body).',
      },
      containsText: { type: 'string', description: 'Wait until text includes this string.' },
      notContainsText: {
        type: 'string',
        description: 'Wait until text no longer includes this string.',
      },
      timeoutMs: { type: 'number', description: 'Maximum waiting time in milliseconds.' },
      pollIntervalMs: {
        type: 'number',
        description: 'Polling interval in milliseconds (default: 3000).',
      },
      packageName: {
        type: 'string',
        description: 'Optional package name for explicit WebView selection.',
      },
    },
    required: ['timeoutMs'],
  };

  /**
   * MCP entry point — delegates to the internal execution method.
   * @param args - Raw arguments from the MCP client (validated against inputSchema).
   * @returns Tool result object with `success` boolean and data/error.
   */
  async execute(args: Record<string, unknown>): Promise<object> {
    return this.executePwWaitForTextChange(args as unknown as PwWaitForTextChangeArgs);
  }

  /**
   * Polls the WebView at `pollIntervalMs` intervals, reading the element's
   * `innerText` and checking `containsText`/`notContainsText` conditions.
   * Returns immediately when conditions are met or on evaluation error.
   * @param args - Validated arguments (selector, containsText, notContainsText, timeoutMs, pollIntervalMs, packageName).
   * @returns A result object with `matched` flag, elapsed time, and current text.
   */
  async executePwWaitForTextChange(args: PwWaitForTextChangeArgs): Promise<object> {
    const selector = args.selector || 'body';
    const timeoutMs = Math.max(1, Math.floor(args.timeoutMs));
    const pollIntervalMs = Math.max(100, Math.floor(args.pollIntervalMs ?? 3000));
    const start = Date.now();
    let currentText = '';

    while (Date.now() - start < timeoutMs) {
      try {
        const expr = `(function(){
        var el = document.querySelector(${JSON.stringify(selector)});
        return el ? (el.innerText || '') : '';
      })()`;
        // biome-ignore lint/performance/noAwaitInLoops: sequential polling required
        const response = await controller.request(
          'evaluate',
          { expression: expr, packageName: args.packageName },
          Math.min(30000, timeoutMs),
        );
        const rec = response as unknown as Record<string, unknown>;
        const val = (rec.result as Record<string, unknown> | undefined)?.value;
        currentText = typeof val === 'string' ? val : String(val ?? '');

        const containsOk = args.containsText ? currentText.includes(args.containsText) : true;
        const notContainsOk = args.notContainsText
          ? !currentText.includes(args.notContainsText)
          : true;
        if (containsOk && notContainsOk) {
          return {
            success: true,
            matched: true,
            elapsedMs: Date.now() - start,
            currentText,
          };
        }
      } catch (error: unknown) {
        return {
          success: false,
          error: error instanceof Error ? error.message : 'pw_wait_for_text_change failed',
          matched: false,
          elapsedMs: Date.now() - start,
          currentText,
        };
      }

      await new Promise((resolve) => setTimeout(resolve, pollIntervalMs));
    }

    return {
      success: true,
      matched: false,
      elapsedMs: Date.now() - start,
      currentText,
    };
  }
}
