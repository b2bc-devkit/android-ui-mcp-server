/**
 * MCP Tool: pw_selectReactComponent
 * Select a React component via injected WebView automation engine.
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

export interface PwSelectReactComponentArgs {
  /** React component query in the format `react=ComponentName[prop=value]`. */
  query: string;
  /** CDP RPC timeout in milliseconds for the select operation (default: 30000). */
  timeoutMs?: number;
  /** Optional package name to explicitly target a specific WebView. */
  packageName?: string;
}

/**
 * Implements the `pw_selectReactComponent` MCP tool.
 * Selects a React component in a WebView using a `react=ComponentName[prop=value]` query via the injected automation engine, with a preflight check for the React DevTools hook.
 */
export class SelectReactComponentTool implements McpTool {
  readonly name = 'pw_selectReactComponent';
  readonly description = 'Select a React component via injected WebView automation engine.';
  readonly inputSchema = {
    type: 'object' as const,
    properties: {
      query: { type: 'string', description: 'react=ComponentName[prop=value]' },
      timeoutMs: {
        type: 'number',
        description: 'CDP RPC timeout in milliseconds for the select operation (default: 30000).',
      },
      packageName: {
        type: 'string',
        description: 'Optional package name for explicit WebView selection',
      },
    },
    required: ['query'],
  };

  /**
   * MCP entry point — delegates to the internal execution method.
   * @param args - Raw arguments from the MCP client (validated against inputSchema).
   * @returns Tool result object with `success` boolean and data/error.
   */
  async execute(args: Record<string, unknown>): Promise<object> {
    return this.executePwSelectReactComponent(args as unknown as PwSelectReactComponentArgs);
  }

  /**
   * Performs a preflight eval to verify the React DevTools global hook is
   * present, then sends a `selectReactComponent` request to the automation
   * engine. Returns a descriptive error if React is not detected.
   * @param args - Validated arguments (query, timeout, packageName).
   * @returns The engine response with the selected component, or a structured failure result on error.
   */
  async executePwSelectReactComponent(args: PwSelectReactComponentArgs): Promise<object> {
    try {
      // Preflight: verify React DevTools global hook is present (same check as pw_getReactTree)
      const preflight = (await controller.request(
        'evaluate',
        {
          expression: `(() => {
        const hook = window.__REACT_DEVTOOLS_GLOBAL_HOOK__;
        const hasHook = !!hook;
        let rendererCount = 0;
        if (hook && hook.renderers) {
          try {
            rendererCount = typeof hook.renderers.size === 'number'
              ? hook.renderers.size
              : Object.keys(hook.renderers).length;
          } catch { rendererCount = 0; }
        }
        return { hasHook, rendererCount, hasRootEl: !!document.getElementById('root') };
      })()`,
          packageName: args.packageName,
        },
        6000,
      )) as {
        result?: { value?: { hasHook?: boolean; rendererCount?: number; hasRootEl?: boolean } };
      };

      const env = preflight?.result?.value ?? {};
      const hasHook = Boolean(env.hasHook);
      const rendererCount = env.rendererCount ?? 0;

      if (!hasHook || rendererCount < 1) {
        return {
          success: false,
          found: false,
          query: args.query,
          environment: {
            reactDetected: false,
            hasDevToolsHook: hasHook,
            rendererCount,
            hasRootEl: Boolean(env.hasRootEl),
          },
          error:
            'React DevTools global hook (__REACT_DEVTOOLS_GLOBAL_HOOK__) not found or no renderer attached. pw_selectReactComponent requires a React app with the DevTools hook enabled (development build or explicitly installed hook).',
          hint: 'Make sure the WebView is running a development build of the React app. Production builds typically strip the DevTools hook. Alternatively try pw_querySelector with a CSS selector.',
        };
      }

      const response = await controller.request(
        'selectReactComponent',
        { query: args.query, packageName: args.packageName },
        args.timeoutMs,
      );
      return response;
    } catch (error: unknown) {
      return await buildPwFailureResult(error, args.packageName);
    }
  }
}
