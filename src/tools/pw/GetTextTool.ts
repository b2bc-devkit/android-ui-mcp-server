/**
 * MCP Tool: pw_getText
 * Playwright-style getText via injected WebView automation engine.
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

export interface PwGetTextArgs {
  /** Playwright-style selector (default: `body`). */
  selector?: string;
  /** When true, return `innerHTML` instead of `innerText` to preserve DOM structure. */
  structured?: boolean;
  /** Maximum character length of returned text; truncation sets `truncated: true`. */
  maxLength?: number;
  /** When set, the returned text starts after the first occurrence of this substring. */
  startAfter?: string;
  /** CDP RPC timeout in milliseconds (default: 30000). */
  timeoutMs?: number;
  /** Optional package name to explicitly target a specific WebView. */
  packageName?: string;
}

/**
 * Implements the `pw_getText` MCP tool.
 * Retrieves text content from an element in a WebView via the injected automation engine, with optional structured HTML, truncation, and start-after slicing.
 */
export class GetTextTool implements McpTool {
  readonly name = 'pw_getText';
  readonly description = `Playwright-style getText via injected WebView automation engine.

By default returns el.innerText (plain text). With structured: true, returns el.innerHTML
preserving DOM structure. Use maxLength to truncate long content (response includes
truncated: true when truncation occurred). Use startAfter to skip content before a
given substring (useful for extracting a section from a long page).`;
  readonly inputSchema = {
    type: 'object' as const,
    properties: {
      selector: { type: 'string', description: 'Playwright-style selector (default: body)' },
      structured: {
        type: 'boolean',
        description:
          'When true, return innerHTML instead of innerText to preserve DOM structure (default: false)',
      },
      maxLength: {
        type: 'number',
        description:
          'Maximum character length of returned text. If exceeded, the text is truncated and truncated: true is set in the response.',
      },
      startAfter: {
        type: 'string',
        description:
          'When set, the returned text starts from the first occurrence of this substring (exclusive). Useful for skipping headers and focusing on a section.',
      },
      timeoutMs: {
        type: 'number',
        description: 'CDP RPC timeout in milliseconds (default: 30000).',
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
    return this.executePwGetText(args as unknown as PwGetTextArgs);
  }

  /**
   * Sends a `getText` request to the injected Playwright automation engine,
   * then post-processes the response at the Node.js level to apply
   * `startAfter` slicing and `maxLength` truncation.
   * @param args - Validated getText arguments (selector, structured, maxLength, startAfter, timeouts).
   * @returns The engine response with text content, or a structured failure result on error.
   */
  async executePwGetText(args: PwGetTextArgs): Promise<object> {
    try {
      const response = await controller.request(
        'getText',
        {
          selector: args.selector || 'body',
          structured: args.structured,
          maxLength: args.startAfter ? undefined : args.maxLength, // fetch full text when startAfter is set
          packageName: args.packageName,
        },
        args.timeoutMs,
      );

      // Post-process: apply startAfter and maxLength at Node.js level
      if (args.startAfter) {
        const rec = response as unknown as Record<string, unknown>;
        const result = rec?.result as Record<string, unknown> | undefined;
        if (result && typeof result.text === 'string') {
          const idx = result.text.indexOf(args.startAfter);
          let sliced = idx >= 0 ? result.text.slice(idx + args.startAfter.length) : result.text;
          const truncated = args.maxLength && sliced.length > args.maxLength;
          if (truncated) sliced = sliced.slice(0, args.maxLength);
          return {
            ...rec,
            result: {
              ...result,
              text: sliced,
              truncated: !!truncated,
              startAfterApplied: idx >= 0,
            },
          };
        }
      }

      return response;
    } catch (error: unknown) {
      return await buildPwFailureResult(error, args.packageName);
    }
  }
}
