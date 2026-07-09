/**
 * MCP Tool: pw_injectScript
 * Inject and execute arbitrary JavaScript in the connected WebView via Chrome DevTools Protocol.
 */

import { PlaywrightController } from '../../playwright/controller.js';
import type { McpTool } from '../McpTool.js';

const controller = PlaywrightController.getInstance();

const ASYNC_IIFE_RE = /^\(async\s*(?:function)?\s*\(/;
const FUNCTION_IIFE_RE = /^\(function\s*\(/;

export interface PwInjectScriptArgs {
  /** JavaScript code to execute in the WebView page context. May use `await`. */
  script: string;
  /** Optional package name to explicitly target a specific WebView. */
  packageName?: string;
}

/**
 * Wraps a script in an async IIFE if it is not already one, enabling top-level
 * `await` and `return` statements.
 * @param script - The raw JavaScript code string.
 * @returns The wrapped (or original) expression string ready for evaluation.
 */
function wrapScript(script: string): string {
  const trimmed = script.trim();
  // If it already looks like an IIFE, use as-is
  if (ASYNC_IIFE_RE.test(trimmed) || FUNCTION_IIFE_RE.test(trimmed)) {
    return trimmed;
  }
  // Wrap in async IIFE so top-level await and return work
  return `(async () => { ${trimmed} })()`;
}

/**
 * Implements the `pw_injectScript` MCP tool.
 * Injects and executes arbitrary JavaScript in the connected WebView via the Chrome DevTools Protocol, with automatic async IIFE wrapping.
 */
export class InjectScriptTool implements McpTool {
  readonly name = 'pw_injectScript';
  readonly description =
    `Inject and execute JavaScript in the connected WebView via Chrome DevTools Protocol.

The script is evaluated in the page context and supports:
- Accessing DOM: document.querySelector, document.getElementById, etc.
- Reading/modifying page state
- Triggering custom events
- Returning values (use \`return\` at the top level or wrap in an IIFE)

The script is auto-wrapped in an async IIFE so you can use \`await\` directly.
Use \`pw_eval\` for one-liner expressions; use \`pw_injectScript\` for multi-line
scripts that need structured logic.

Examples:
- Check page title: \`return document.title\`
- Get element count: \`return document.querySelectorAll('button').length\`
- Trigger a click: \`document.querySelector('#submit').click(); return true\`
- Await something: \`await new Promise(r => setTimeout(r, 100)); return window.myState\``;
  readonly inputSchema = {
    type: 'object' as const,
    properties: {
      script: {
        type: 'string',
        description: 'JavaScript code to execute in the WebView page context. May use await.',
      },
      packageName: {
        type: 'string',
        description:
          'Optional package name for explicit WebView selection when multiple WebViews are present',
      },
    },
    required: ['script'],
  };

  /**
   * MCP entry point — delegates to the internal execution method.
   * @param args - Raw arguments from the MCP client (validated against inputSchema).
   * @returns Tool result object with `success` boolean and data/error.
   */
  async execute(args: Record<string, unknown>): Promise<object> {
    return this.executePwInjectScript(args as unknown as PwInjectScriptArgs);
  }

  /**
   * Wraps the script in an async IIFE (if needed) and evaluates it in the
   * WebView via the Playwright controller's `evaluate` request.
   * @param args - Validated arguments (script, packageName).
   * @returns The engine response on success, or a failure result with the error message.
   */
  async executePwInjectScript(args: PwInjectScriptArgs): Promise<object> {
    try {
      const expression = wrapScript(args.script);
      const response = await controller.request('evaluate', {
        expression,
        packageName: args.packageName,
      });
      return { success: true, ...response };
    } catch (error: unknown) {
      return {
        success: false,
        // biome-ignore lint/nursery/noBaseToString: String() on unknown error is intentional
        error: error instanceof Error ? error.message : String(error),
      };
    }
  }
}
