/**
 * MCP Tool: pw_eval
 * Playwright-style evaluate via injected WebView automation engine.
 */

import { isPlaywrightBootstrapError, PlaywrightController } from '../../playwright/controller.js';
import { getChromeDevToolsBridge } from '../../webview/chromeDevTools.js';
import type { McpTool } from '../McpTool.js';

const controller = PlaywrightController.getInstance();

const IIFE_FUNCTION_RE = /^\(\s*(function|async\s+function|\()/;
const IIFE_ASYNC_ARROW_RE = /^\(\s*async\s*\(/;
const STATEMENT_KEYWORDS_RE =
  /^(var|let|const|function|class|if|for|while|do|switch|try|return|throw)\b/;
const TIMEOUT_RE = /timeout/i;

/** Extracts a human-readable message from an unknown error value. */
function getErrorMessage(error: unknown): string {
  if (error instanceof Error) {
    return error.message;
  }
  if (typeof error === 'string') {
    return error;
  }
  return 'Playwright WebView request failed';
}

/**
 * Returns a user-facing hint string for known WebView bootstrap errors.
 * @param error - The caught error (checked via `isPlaywrightBootstrapError`).
 * @param packageName - Optional package name used to personalise the hint.
 * @returns A hint string, or `undefined` if the error is not a bootstrap error.
 */
function getBootstrapHint(error: unknown, packageName?: string): string | undefined {
  if (!isPlaywrightBootstrapError(error)) {
    return undefined;
  }

  switch (error.code) {
    case 'NO_WEBVIEW_AVAILABLE':
      return 'Open a screen that actually renders WebView content and make sure WebView debugging is enabled in the app.';
    case 'PREFERRED_PACKAGE_WEBVIEW_NOT_FOUND':
      return packageName
        ? `The package '${packageName}' currently has no debuggable WebView. Launch the relevant screen first, then retry.`
        : 'The requested package currently has no debuggable WebView. Launch the relevant screen first, then retry.';
    case 'MULTIPLE_WEBVIEWS_REQUIRE_SELECTION':
      return 'More than one debuggable WebView is available. Pass packageName explicitly to target the correct app.';
    case 'WEBVIEW_CONNECT_FAILED':
      return 'The WebView was discovered but Chrome DevTools could not attach. Keep the WebView visible and verify debugging is enabled.';
    case 'WEBVIEW_ENUMERATION_FAILED':
      return 'WebView enumeration failed. Check device connectivity and retry once the app screen is visible.';
    default:
      return undefined;
  }
}

/**
 * Builds a structured failure result object from a caught error, enriching it
 * with bootstrap hints, CSP diagnostics, and troubleshooting steps.
 * @param error - The caught error from a Playwright controller request.
 * @param packageName - Optional package name to include in the result.
 * @returns A tool result object with `success: false` and diagnostic metadata.
 */
async function buildPwFailureResult(error: unknown, packageName?: string): Promise<object> {
  const result: Record<string, unknown> = {
    success: false,
    error: getErrorMessage(error),
  };

  const hint = getBootstrapHint(error, packageName);
  if (hint) {
    result.hint = hint;
  }

  if (error instanceof Error && error.message.includes('Playwright RPC timeout')) {
    const bridge = getChromeDevToolsBridge();
    const cspInfo = await bridge.detectCspBlocking();

    if (cspInfo.blocked) {
      result.cspBlocking = true;
      result.hint =
        'CSP (Content-Security-Policy) in this WebView blocks unsafe-eval, which prevents the ' +
        'Playwright automation engine from being injected. ' +
        'All pw_* tools require eval access. Options: ' +
        '(1) Disable CSP for debug builds: allow unsafe-eval in the Content-Security-Policy, ' +
        '(2) Use ui_* native tools or ui_webview CDP commands instead. ' +
        'Run ui_webview connect then pw_getPageInfo to confirm current page URL/title without eval.';
      result.troubleshooting = [
        'pw_getPageInfo — get URL/title without eval (works even with CSP)',
        'ui_webview evaluate — basic CDP eval (may also be blocked by strict CSP)',
        'ui_findElements with webview:true and css selector — uses DOM.querySelectorAll, not eval',
        'Remove or relax the CSP unsafe-eval restriction in the app for debug/test builds',
      ];
      if (cspInfo.directive) {
        result.cspDirective = cspInfo.directive;
      }
    } else {
      result.hint =
        'Playwright RPC timeout: the injected automation engine did not respond in time. Common causes: ' +
        '(1) WebView is not visible or lost its connection, ' +
        '(2) Heavy JavaScript workload. ' +
        'Steps to fix: run ui_webview connect to re-establish the session, then retry. ' +
        'You can also increase the timeout with the timeoutMs parameter (default: 30000ms).';
      result.troubleshooting = [
        'ui_webview list — verify a debuggable WebView is available',
        'ui_webview connect — re-establish WebView CDP session',
        'Increase timeoutMs parameter to 60000 or more for slow pages',
      ];
    }
  }

  if (isPlaywrightBootstrapError(error)) {
    result.code = error.code;
    if (error.preferredPackageName) {
      result.packageName = error.preferredPackageName;
    } else if (packageName) {
      result.packageName = packageName;
    }
    if (error.availablePackages.length > 0) {
      result.availablePackages = error.availablePackages;
    }
  } else if (packageName) {
    result.packageName = packageName;
  }

  return result;
}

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

// Sentinel prefix for captured JS errors — NUL-free, unlikely to appear in real values
const MCP_EVAL_ERROR_SENTINEL = '__MCP_EVAL_JS_ERR_7f3a9bc__:';

export interface PwEvalArgs {
  /** JavaScript expression to evaluate in the WebView page context. */
  expression: string;
  /** CDP RPC timeout in milliseconds (default: 30000). Increase for slow scripts. */
  timeoutMs?: number;
  /** Optional package name to explicitly target a specific WebView. */
  packageName?: string;
}

/**
 * Implements the `pw_eval` MCP tool.
 * Evaluates a JavaScript expression in a WebView via the injected Playwright automation engine,
 * with automatic IIFE wrapping, error capture, and DOM collection serialization.
 */
export class EvalTool implements McpTool {
  readonly name = 'pw_eval';
  readonly description = `Playwright-style evaluate via injected WebView automation engine.

Multi-statement expressions and those containing variable declarations (var/let/const) or
return statements are automatically wrapped in an IIFE unless already an IIFE.

DOM collections (NodeList, HTMLCollection) and Elements are auto-serialized to structured
objects instead of returning empty {}. The response includes a resultType field indicating
the type of the evaluated value (e.g. 'string', 'number', 'array', 'Element', 'NodeList').`;
  readonly inputSchema = {
    type: 'object' as const,
    properties: {
      expression: {
        type: 'string',
        description:
          'JavaScript expression to evaluate. Single-expression values are passed as-is; multi-statement or declaration-containing code is auto-wrapped in an IIFE.',
      },
      timeoutMs: {
        type: 'number',
        description:
          'CDP RPC timeout in milliseconds (default: 30000). Increase for scripts that produce results slowly.',
      },
      packageName: {
        type: 'string',
        description: 'Optional package name for explicit WebView selection',
      },
    },
    required: ['expression'],
  };

  /**
   * MCP entry point — delegates to the internal execution method.
   * @param args - Raw arguments from the MCP client (validated against inputSchema).
   * @returns Tool result object with `success` boolean and data/error.
   */
  async execute(args: Record<string, unknown>): Promise<object> {
    return this.executePwEval(args as unknown as PwEvalArgs);
  }

  /**
   * Evaluates a JavaScript expression in the WebView, wrapping multi-statement
   * code in an IIFE, capturing JS exceptions as return values, and enriching
   * non-bootstrap failures with WebView accessibility diagnostics.
   * @param args - Validated eval arguments (expression, timeout, packageName).
   * @returns The engine response with the evaluated value, or a structured failure result on error.
   */
  // biome-ignore lint/complexity/noExcessiveCognitiveComplexity: JS eval with IIFE wrapping, error sentinel parsing, and WebView diagnostics
  async executePwEval(args: PwEvalArgs): Promise<object> {
    try {
      const innerExpression = shouldWrapInIIFE(args.expression)
        ? `(function(){${args.expression}})()`
        : args.expression;

      // Wrap in try/catch so JS exceptions are returned as values instead of being lost
      const expression = `(function(){try{return(${innerExpression});}catch(__e){return${JSON.stringify(MCP_EVAL_ERROR_SENTINEL)}+String(__e&&__e.message?__e.message:__e)+'\\n---STACK---\\n'+String(__e&&__e.stack?__e.stack.substring(0,600):'');}})()`;
      const response = await controller.request(
        'evaluate',
        { expression, packageName: args.packageName },
        args.timeoutMs,
      );

      // Detect captured JS error sentinel
      const rec = response as unknown as Record<string, unknown>;
      const evalResult = rec?.result as Record<string, unknown> | undefined;
      const evalValue = evalResult?.value;
      if (typeof evalValue === 'string' && evalValue.startsWith(MCP_EVAL_ERROR_SENTINEL)) {
        const body = evalValue.slice(MCP_EVAL_ERROR_SENTINEL.length);
        const stackSep = '\n---STACK---\n';
        const sepIdx = body.indexOf(stackSep);
        const errorMsg = sepIdx >= 0 ? body.slice(0, sepIdx) : body;
        const errorStack = sepIdx >= 0 ? body.slice(sepIdx + stackSep.length) : '';
        return {
          ...rec,
          result: {
            value: null,
            resultType: 'error',
            error: errorMsg,
            ...(errorStack ? { stack: errorStack } : {}),
          },
        };
      }
      return response;
    } catch (error: unknown) {
      const baseResult = (await buildPwFailureResult(error, args.packageName)) as Record<
        string,
        unknown
      >;

      // For non-bootstrap errors (e.g. script evaluation timeout, CDP disconnect),
      // gather WebView accessibility diagnostics to help the caller debug the issue.
      if (!isPlaywrightBootstrapError(error)) {
        try {
          const bridge = getChromeDevToolsBridge();
          const webviews = await bridge.listWebViews();
          const wvSummary = webviews.map((wv) => ({
            packageName: wv.packageName,
            title: wv.title,
            url: wv.url,
          }));
          baseResult.diagnostics = {
            availableWebViews: wvSummary,
            hint:
              wvSummary.length === 0
                ? 'No debuggable WebViews found. Ensure WebView.setWebContentsDebuggingEnabled(true) is called and the WebView screen is visible.'
                : `${wvSummary.length} WebView(s) available. The script may have timed out or thrown an unhandled exception.`,
          };
        } catch {
          // Diagnostic fetch failed — include a minimal hint instead
          baseResult.diagnostics = {
            hint: 'Could not enumerate WebViews. Check ADB connectivity and ensure the app is running.',
          };
        }

        if (error instanceof Error && TIMEOUT_RE.test(error.message)) {
          try {
            const pageInfo = await controller.request(
              'evaluate',
              {
                expression: `(() => ({ readyState: document.readyState, title: document.title || '', url: location.href || '' }))()`,
                packageName: args.packageName,
              },
              5000,
            );
            const info = (pageInfo as unknown as Record<string, unknown>).result as
              | Record<string, unknown>
              | undefined;
            baseResult.domState = info?.value;
          } catch {
            baseResult.domState = { unavailable: true };
          }
        }
      }

      return baseResult;
    }
  }
}
