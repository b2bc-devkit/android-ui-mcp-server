/**
 * MCP Tool: pw_getReactTree
 * Get React component tree via injected WebView automation engine.
 */

import { isPlaywrightBootstrapError, PlaywrightController } from '../../playwright/controller.js';
import { getChromeDevToolsBridge } from '../../webview/chromeDevTools.js';
import type { McpTool } from '../McpTool.js';

const controller = PlaywrightController.getInstance();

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

export interface PwGetReactTreeArgs {
  /** Maximum depth to traverse in the React fiber tree (default: 10). */
  maxDepth?: number;
  /** CDP RPC timeout in milliseconds for the tree fetch (default: 30000). */
  timeoutMs?: number;
  /** Optional package name to explicitly target a specific WebView. */
  packageName?: string;
}

/**
 * Builds an empty React tree result with metadata, used for fast-fail when
 * React is not detected or the WebView is unavailable.
 * @param args - The original request arguments (for maxDepth echo).
 * @param warning - Human-readable warning message.
 * @param details - Optional extra diagnostic fields to include.
 * @returns A JSON-RPC-style result object with empty roots and meta.
 */
function buildEmptyReactTreeResult(
  args: PwGetReactTreeArgs,
  warning: string,
  details?: Record<string, unknown>,
): object {
  return {
    jsonrpc: '2.0',
    result: {
      roots: [],
      meta: {
        nodeCount: 0,
        maxNodes: 1200,
        maxDepth: typeof args.maxDepth === 'number' ? args.maxDepth : 10,
        truncated: false,
        reactDetected: false,
        hasRootEl: false,
        rendererCount: 0,
        webViewDetected: false,
      },
      warning,
      ...(details ? { details } : {}),
    },
  };
}

/**
 * Implements the `pw_getReactTree` MCP tool.
 * Retrieves the React component tree from a WebView via the injected automation engine, with a preflight check for the React DevTools hook.
 */
export class GetReactTreeTool implements McpTool {
  readonly name = 'pw_getReactTree';
  readonly description = 'Get React component tree via injected WebView automation engine.';
  readonly inputSchema = {
    type: 'object' as const,
    properties: {
      maxDepth: { type: 'number', description: 'Maximum depth to traverse' },
      timeoutMs: {
        type: 'number',
        description:
          'CDP RPC timeout in milliseconds for the tree fetch (default: 30000). Increase for large trees or slow WebViews.',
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
    return this.executePwGetReactTree(args as unknown as PwGetReactTreeArgs);
  }

  /**
   * Performs a preflight eval to check for the React DevTools global hook,
   * then requests the full React tree from the automation engine. Returns an
   * empty tree fast-fail result if React is not detected or the WebView is
   * unavailable.
   * @param args - Validated arguments (maxDepth, timeout, packageName).
   * @returns The engine response with the React tree, or an empty/failure result.
   */
  async executePwGetReactTree(args: PwGetReactTreeArgs): Promise<object> {
    try {
      const preflight = await controller.request(
        'evaluate',
        {
          expression: `(() => {
        const hook = window.__REACT_DEVTOOLS_GLOBAL_HOOK__;
        const hasHook = !!hook;

        let rendererCount = 0;
        if (hook && hook.renderers) {
          if (typeof hook.renderers.size === 'number') {
            rendererCount = hook.renderers.size;
          } else {
            try {
              rendererCount = Object.keys(hook.renderers).length;
            } catch {
              rendererCount = 0;
            }
          }
        }

        return {
          hasHook,
          rendererCount,
          hasRootEl: !!document.getElementById('root')
        };
      })()`,
          packageName: args.packageName,
        },
        8000,
      );

      const preflightValue = ((preflight as { result?: { value?: unknown } }).result?.value ||
        {}) as {
        hasHook?: boolean;
        rendererCount?: number;
        hasRootEl?: boolean;
      };

      if (
        !preflightValue.hasHook ||
        !preflightValue.rendererCount ||
        preflightValue.rendererCount < 1
      ) {
        return {
          jsonrpc: '2.0',
          result: {
            roots: [],
            meta: {
              nodeCount: 0,
              maxNodes: 1200,
              maxDepth: typeof args.maxDepth === 'number' ? args.maxDepth : 10,
              truncated: false,
              reactDetected: false,
              hasRootEl: !!preflightValue.hasRootEl,
              rendererCount: preflightValue.rendererCount || 0,
              webViewDetected: true,
            },
            warning:
              'React hook not available in current WebView context. Returning empty tree (fast-fail).',
          },
        };
      }

      const response = await controller.request(
        'getReactTree',
        { maxDepth: args.maxDepth, packageName: args.packageName },
        args.timeoutMs,
      );
      return response;
    } catch (error: unknown) {
      if (isPlaywrightBootstrapError(error)) {
        return buildEmptyReactTreeResult(
          args,
          'WebView is not available for React inspection right now. Returning empty tree (fast-fail).',
          {
            code: error.code,
            packageName: error.preferredPackageName || args.packageName,
            availablePackages: error.availablePackages,
            hint: getBootstrapHint(error, args.packageName),
          },
        );
      }

      return await buildPwFailureResult(error, args.packageName);
    }
  }
}
