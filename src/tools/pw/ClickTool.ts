/**
 * MCP Tool: pw_click
 * Playwright-style click via injected WebView automation engine.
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

  // Specific hint for RPC timeout — most common user-facing failure
  if (error instanceof Error && error.message.includes('Playwright RPC timeout')) {
    // Probe for CSP blocking — the most likely cause of a silent RPC timeout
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

export interface PwClickArgs {
  /** Playwright-style selector (CSS, XPath, `text=`, `role=`, etc.). */
  selector: string;
  /** Playwright operation timeout in milliseconds. */
  timeout?: number;
  /** CDP RPC timeout in milliseconds (default: 30000). Increase for slow WebViews. */
  timeoutMs?: number;
  /** When true, resolve the React fiber and invoke `onClick` directly instead of dispatching a DOM event. */
  reactClick?: boolean;
  /** When true, verify that a React commit and/or DOM mutation occurred after the click. */
  verifyAction?: boolean;
  /** Optional package name to explicitly target a specific WebView. */
  packageName?: string;
}

/**
 * Implements the `pw_click` MCP tool.
 * Clicks on an element in a WebView using a Playwright-style selector via the injected automation engine.
 */
export class ClickTool implements McpTool {
  readonly name = 'pw_click';
  readonly description = `Playwright-style click via injected WebView automation engine.

When reactClick is true, the tool first resolves the React fiber tree from the DOM element
and invokes memoizedProps.onClick() directly, bypassing React 18+ event delegation. Falls
back to standard DOM dispatch if no React handler is found.

When verifyAction is true, the response includes a verification object indicating whether
a React commit and/or DOM mutation occurred after the click.`;
  readonly inputSchema = {
    type: 'object' as const,
    properties: {
      selector: { type: 'string', description: 'Playwright-style selector' },
      timeout: {
        type: 'number',
        description: 'Playwright operation timeout in milliseconds (default: per-browser default)',
      },
      timeoutMs: {
        type: 'number',
        description:
          'CDP RPC timeout in milliseconds — how long to wait for the injected script to respond (default: 30000). Increase when WebView or page is slow to respond.',
      },
      reactClick: {
        type: 'boolean',
        description:
          'When true, resolve React fiber and invoke onClick from memoizedProps directly, bypassing DOM event delegation. Falls back to standard DOM click if no handler found. (default: false)',
      },
      verifyAction: {
        type: 'boolean',
        description:
          'When true, capture commit counter and DOM mutation state before/after click to verify whether the action had an effect. (default: false)',
      },
      packageName: {
        type: 'string',
        description: 'Optional package name for explicit WebView selection',
      },
    },
    required: ['selector'],
  };

  /**
   * MCP entry point — delegates to the internal execution method.
   * @param args - Raw arguments from the MCP client (validated against inputSchema).
   * @returns Tool result object with `success` boolean and data/error.
   */
  async execute(args: Record<string, unknown>): Promise<object> {
    return this.executePwClick(args as unknown as PwClickArgs);
  }

  /**
   * Sends a `click` request to the injected Playwright automation engine.
   * @param args - Validated click arguments (selector, timeouts, React/verify options).
   * @returns The engine response on success, or a structured failure result on error.
   */
  async executePwClick(args: PwClickArgs): Promise<object> {
    try {
      const response = await controller.request(
        'click',
        {
          selector: args.selector,
          timeout: args.timeout,
          reactClick: args.reactClick,
          verifyAction: args.verifyAction,
          packageName: args.packageName,
        },
        args.timeoutMs,
      );
      return response;
    } catch (error: unknown) {
      return await buildPwFailureResult(error, args.packageName);
    }
  }
}
