/**
 * MCP Tool: pw_poll_eval
 * Run pw_eval repeatedly until stop condition is met or maxIterations is reached.
 */

import { PlaywrightController } from '../../playwright/controller.js';
import type { McpTool } from '../McpTool.js';

const controller = PlaywrightController.getInstance();

const IIFE_FUNCTION_RE = /^\(\s*(function|async\s+function|\()/;
const IIFE_ASYNC_ARROW_RE = /^\(\s*async\s*\(/;
const STATEMENT_KEYWORDS_RE =
  /^(var|let|const|function|class|if|for|while|do|switch|try|return|throw)\b/;

/**
 * Determines whether a JavaScript expression should be wrapped in an IIFE.
 * Multi-statement code, declarations (var/let/const), and return/throw
 * statements require an IIFE wrapper to be valid as a single eval expression.
 * @param expression - The raw JavaScript expression string.
 * @returns `true` if the expression needs IIFE wrapping, `false` otherwise.
 */
function shouldWrapInIIFE(expression: string): boolean {
  const trimmed = expression.trim();
  // Already an IIFE
  if (IIFE_FUNCTION_RE.test(trimmed) || IIFE_ASYNC_ARROW_RE.test(trimmed)) {
    return false;
  }
  // Contains statement-level constructs that require a block scope
  if (STATEMENT_KEYWORDS_RE.test(trimmed)) {
    return true;
  }
  // Contains multiple statements (semicolons not inside strings/parens)
  let depth = 0;
  let inStr: string | null = null;
  for (let ci = 0; ci < trimmed.length; ci++) {
    const ch = trimmed[ci];
    if (inStr) {
      if (ch === inStr && trimmed[ci - 1] !== '\\') inStr = null;
    } else if (ch === '"' || ch === "'" || ch === '`') {
      inStr = ch;
    } else if (ch === '(' || ch === '[' || ch === '{') {
      depth++;
    } else if (ch === ')' || ch === ']' || ch === '}') {
      depth--;
    } else if (ch === ';' && depth === 0) {
      return true;
    }
  }
  return false;
}

export interface PwPollEvalArgs {
  /** JavaScript expression executed in each iteration. */
  expression: string;
  /** JavaScript boolean expression evaluated with local variable `result` from the current iteration. */
  stopCondition: string;
  /** Maximum number of polling iterations. */
  maxIterations: number;
  /** Delay between iterations in milliseconds. */
  intervalMs: number;
  /** When true, return all iteration results; otherwise only the last one. */
  returnAll?: boolean;
  /** Per-iteration RPC timeout for evaluate (default: 30000). */
  timeoutMs?: number;
  /** Optional package name to explicitly target a specific WebView. */
  packageName?: string;
}

/**
 * Implements the `pw_poll_eval` MCP tool.
 * Repeatedly evaluates a JavaScript expression in a WebView until a stop condition is met or `maxIterations` is reached.
 */
export class PollEvalTool implements McpTool {
  readonly name = 'pw_poll_eval';
  readonly description =
    'Run pw_eval repeatedly until stop condition is met or maxIterations is reached.';
  readonly inputSchema = {
    type: 'object' as const,
    properties: {
      expression: {
        type: 'string',
        description: 'JavaScript expression executed in each iteration.',
      },
      stopCondition: {
        type: 'string',
        description:
          'JavaScript boolean expression evaluated with local variable `result` from current iteration.',
      },
      maxIterations: { type: 'number', description: 'Maximum number of polling iterations.' },
      intervalMs: { type: 'number', description: 'Delay between iterations in milliseconds.' },
      returnAll: {
        type: 'boolean',
        description: 'When true, return all iteration results; otherwise only the last one.',
      },
      timeoutMs: {
        type: 'number',
        description: 'Per-iteration RPC timeout for evaluate (default: 30000).',
      },
      packageName: {
        type: 'string',
        description: 'Optional package name for explicit WebView selection.',
      },
    },
    required: ['expression', 'stopCondition', 'maxIterations', 'intervalMs'],
  };

  /**
   * MCP entry point — delegates to the internal execution method.
   * @param args - Raw arguments from the MCP client (validated against inputSchema).
   * @returns Tool result object with `success` boolean and data/error.
   */
  async execute(args: Record<string, unknown>): Promise<object> {
    return this.executePwPollEval(args as unknown as PwPollEvalArgs);
  }

  /**
   * Polls the WebView by evaluating the expression each iteration, checking the
   * stop condition, and sleeping `intervalMs` between iterations. Returns all
   * or only the last result depending on `returnAll`.
   * @param args - Validated polling arguments (expression, stopCondition, maxIterations, intervalMs, returnAll, timeout, packageName).
   * @returns A result object with iteration results, count, and stopped flag.
   */
  async executePwPollEval(args: PwPollEvalArgs): Promise<object> {
    const results: string[] = [];
    const maxIterations = Math.max(1, Math.floor(args.maxIterations));
    const intervalMs = Math.max(0, Math.floor(args.intervalMs));
    const perEvalTimeout = args.timeoutMs ?? 30000;

    for (let i = 0; i < maxIterations; i++) {
      try {
        const wrappedExpr = shouldWrapInIIFE(args.expression)
          ? `(function(){${args.expression}})()`
          : args.expression;
        // biome-ignore lint/performance/noAwaitInLoops: sequential polling required
        const evalResponse = await controller.request(
          'evaluate',
          { expression: wrappedExpr, packageName: args.packageName },
          perEvalTimeout,
        );

        const evalRec = evalResponse as unknown as Record<string, unknown>;
        const evalResult = evalRec.result as Record<string, unknown> | undefined;
        const current = evalResult?.value;
        const currentString =
          typeof current === 'string' ? current : JSON.stringify(current ?? null);
        results.push(currentString);

        const stopCheckExpr = `(function(){
        var result = ${JSON.stringify(current)};
        try {
          return !!(${args.stopCondition});
        } catch (e) {
          return false;
        }
      })()`;

        const stopResponse = await controller.request(
          'evaluate',
          { expression: stopCheckExpr, packageName: args.packageName },
          perEvalTimeout,
        );
        const stopRec = stopResponse as unknown as Record<string, unknown>;
        const stopValue = (stopRec.result as Record<string, unknown> | undefined)?.value;
        const stopped = stopValue === true;

        if (stopped) {
          return {
            success: true,
            results: args.returnAll ? results : results.slice(-1),
            iterations: i + 1,
            stopped: true,
          };
        }

        if (i < maxIterations - 1 && intervalMs > 0) {
          await new Promise((resolve) => setTimeout(resolve, intervalMs));
        }
      } catch (error: unknown) {
        return {
          success: false,
          error: error instanceof Error ? error.message : 'pw_poll_eval failed',
          results: args.returnAll ? results : results.slice(-1),
          iterations: i + 1,
          stopped: false,
        };
      }
    }

    return {
      success: true,
      results: args.returnAll ? results : results.slice(-1),
      iterations: maxIterations,
      stopped: false,
    };
  }
}
