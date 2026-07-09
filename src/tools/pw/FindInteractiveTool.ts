/**
 * MCP Tool: pw_find_interactive
 * Find interactive elements with optional React handler metadata.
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

export interface PwFindInteractiveArgs {
  /** Filter interactive element type (default: `all`). */
  filter?: 'buttons' | 'inputs' | 'links' | 'context-menu-targets' | 'all';
  /** CDP RPC timeout in milliseconds (default: 30000). */
  timeoutMs?: number;
  /** Optional package name to explicitly target a specific WebView. */
  packageName?: string;
}

/**
 * Implements the `pw_find_interactive` MCP tool.
 * Finds interactive elements (buttons, inputs, links, etc.) in a WebView, reporting React handler metadata when available.
 */
export class FindInteractiveTool implements McpTool {
  readonly name = 'pw_find_interactive';
  readonly description = 'Find interactive elements with optional React handler metadata.';
  readonly inputSchema = {
    type: 'object' as const,
    properties: {
      filter: {
        type: 'string',
        enum: ['buttons', 'inputs', 'links', 'context-menu-targets', 'all'],
        description: 'Filter interactive element type (default: all).',
      },
      timeoutMs: {
        type: 'number',
        description: 'CDP RPC timeout in milliseconds (default: 30000).',
      },
      packageName: {
        type: 'string',
        description: 'Optional package name for explicit WebView selection.',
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
    return this.executePwFindInteractive(args as unknown as PwFindInteractiveArgs);
  }

  /**
   * Evaluates an inline script in the WebView that queries all interactive
   * elements, extracts their CSS path, bounding rect, and React handler types,
   * then filters by the requested category.
   * @param args - Validated find-interactive arguments (filter, timeouts).
   * @returns The engine response containing the matched element list, or a structured failure result on error.
   */
  async executePwFindInteractive(args: PwFindInteractiveArgs): Promise<object> {
    const filter = args.filter || 'all';
    const expression = `(function(){
    function cssPath(el){
      if (!(el instanceof Element)) return '';
      var path=[]; while(el && el.nodeType===1 && path.length<5){
        var sel=el.nodeName.toLowerCase();
        if(el.id){ sel += '#' + el.id; path.unshift(sel); break; }
        var cls=(el.className && typeof el.className==='string') ? el.className.trim().split(/s+/).slice(0,2).join('.') : '';
        if(cls) sel += '.' + cls;
        path.unshift(sel); el = el.parentElement;
      }
      return path.join(' > ');
    }
    function getReactProps(el){
      var k = Object.keys(el || {}).find(function(x){ return x.indexOf('__reactProps$')===0; });
      return k ? el[k] : null;
    }
    var candidates = Array.from(document.querySelectorAll('button, input, textarea, select, a, [role="button"], [onclick], [tabindex]'));
    var out = candidates.map(function(el){
      var rect = el.getBoundingClientRect();
      var rp = getReactProps(el) || {};
      var handlerTypes = ['onClick','onContextMenu','onMouseDown','onChange','onInput'].filter(function(k){ return typeof rp[k]==='function'; });
      return {
        tag: el.tagName.toLowerCase(),
        text: (el.textContent || '').trim().substring(0,120),
        selector: cssPath(el),
        rect: { x: rect.x, y: rect.y, width: rect.width, height: rect.height },
        hasReactHandler: handlerTypes.length > 0,
        handlerTypes: handlerTypes
      };
    }).filter(function(item){
      if (${JSON.stringify(filter)} === 'buttons') return item.tag === 'button';
      if (${JSON.stringify(filter)} === 'inputs') return item.tag === 'input' || item.tag === 'textarea' || item.tag === 'select';
      if (${JSON.stringify(filter)} === 'links') return item.tag === 'a';
      if (${JSON.stringify(filter)} === 'context-menu-targets') return item.handlerTypes.indexOf('onContextMenu') >= 0;
      return true;
    });
    return out.slice(0, 300);
  })()`;

    try {
      const response = await controller.request(
        'evaluate',
        { expression, packageName: args.packageName },
        args.timeoutMs,
      );
      return response;
    } catch (error: unknown) {
      return await buildPwFailureResult(error, args.packageName);
    }
  }
}
