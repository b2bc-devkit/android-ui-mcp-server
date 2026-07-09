/**
 * MCP Tool: pw_reactClick
 * Click a React component by resolving its fiber tree and invoking the handler from memoizedProps directly.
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

export interface PwReactClickArgs {
  /** CSS selector to find the target element. Either this or `textContent` is required. */
  selector?: string;
  /** Find the most specific element whose textContent contains this string. */
  textContent?: string;
  /** Which React event handler to invoke: `onClick` (default), `onContextMenu`, or `onMouseDown`. */
  eventType?: 'click' | 'contextmenu' | 'mousedown';
  /** How many levels up the React fiber tree to search for the handler (default: 15). */
  maxFiberDepth?: number;
  /** Additional synthetic event properties to merge (e.g. `{ clientX: 100, clientY: 200 }`). */
  payload?: Record<string, unknown>;
  /** Timeout in milliseconds to wait for element visibility when using selector. */
  timeout?: number;
  /** CDP RPC timeout in milliseconds (default: 30000). */
  timeoutMs?: number;
  /** Optional package name to explicitly target a specific WebView. */
  packageName?: string;
}

/**
 * Implements the `pw_reactClick` MCP tool.
 * Clicks a React component by resolving its fiber tree and invoking the handler from `memoizedProps` directly, bypassing DOM event delegation.
 */
export class ReactClickTool implements McpTool {
  readonly name = 'pw_reactClick';
  readonly description =
    `Click a React component by resolving its fiber tree and invoking the handler from memoizedProps directly.

Unlike pw_click, this tool ONLY uses the React fiber path — no DOM events are dispatched.
This is the recommended approach for React 18+ apps where synthetic MouseEvent dispatch
does not propagate through React's event delegation on the root container.

The tool walks up the fiber tree from the matched DOM element to find the nearest
handler in memoizedProps and calls it with a synthetic event object.

Supports finding elements by CSS selector (selector) or by visible text content (textContent).
Use eventType to trigger onClick (default), onContextMenu, or onMouseDown.
Use maxFiberDepth to control how deep the fiber tree walk goes (default: 15).

Returns success, foundAt (fiber depth), elementTag, and handlerName.`;
  readonly inputSchema = {
    type: 'object' as const,
    properties: {
      selector: {
        type: 'string',
        description:
          'CSS selector to find the target element. Either selector or textContent is required.',
      },
      textContent: {
        type: 'string',
        description:
          'Find the most specific element whose textContent contains this string. Preferred over selector for React components that lack stable CSS classes.',
      },
      eventType: {
        type: 'string',
        enum: ['click', 'contextmenu', 'mousedown'],
        description:
          'Which React event handler to invoke: onClick (default), onContextMenu, or onMouseDown.',
      },
      maxFiberDepth: {
        type: 'number',
        description:
          'How many levels up the React fiber tree to search for the handler (default: 15).',
      },
      payload: {
        type: 'object',
        description:
          'Additional synthetic event properties to merge (e.g. { clientX: 100, clientY: 200 }).',
      },
      timeout: {
        type: 'number',
        description:
          'Timeout in milliseconds to wait for element visibility when using selector (default: 30000)',
      },
      timeoutMs: {
        type: 'number',
        description: 'CDP RPC timeout in milliseconds (default: 30000)',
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
    return this.executePwReactClick(args as unknown as PwReactClickArgs);
  }

  /**
   * Invokes a React event handler directly from the fiber tree. Uses a fast
   * path (engine's built-in `reactClick`) for basic selector-only calls, and
   * falls back to a custom inline script for textContent matching, custom
   * event types, fiber depth control, or extra payload.
   * @param args - Validated React click arguments (selector/textContent, eventType, fiber depth, payload, timeouts).
   * @returns The engine response with `foundAt` depth and handler name, or a structured failure result on error.
   */
  async executePwReactClick(args: PwReactClickArgs): Promise<object> {
    // Fast path: delegate to engine's built-in reactClick when only basic selector is used
    if (
      args.selector &&
      !args.textContent &&
      !args.eventType &&
      !args.maxFiberDepth &&
      !args.payload
    ) {
      try {
        const response = await controller.request(
          'reactClick',
          {
            selector: args.selector,
            timeout: args.timeout,
            packageName: args.packageName,
          },
          args.timeoutMs,
        );
        return response;
      } catch (error: unknown) {
        return await buildPwFailureResult(error, args.packageName);
      }
    }

    if (!args.selector && !args.textContent) {
      return { success: false, error: 'Either selector or textContent is required' };
    }

    const maxDepth = args.maxFiberDepth ?? 15;
    const eventType = args.eventType ?? 'click';
    const handlerName =
      eventType === 'contextmenu'
        ? 'onContextMenu'
        : eventType === 'mousedown'
          ? 'onMouseDown'
          : 'onClick';
    const extraPayloadJson = args.payload ? JSON.stringify(args.payload) : '{}';

    const findElementJS = args.textContent
      ? `(function(){var t=${JSON.stringify(args.textContent)};var els=Array.from(document.querySelectorAll('*'));var c=els.filter(function(e){return e.textContent&&e.textContent.trim().includes(t)&&e.textContent.trim().length<300;});c.sort(function(a,b){return a.textContent.length-b.textContent.length;});return c[0]||null;})()`
      : `document.querySelector(${JSON.stringify(args.selector)})`;

    const notFoundMsg = args.textContent
      ? `'No element found with textContent containing: '+${JSON.stringify(args.textContent)}`
      : `'No element found for selector: '+${JSON.stringify(args.selector)}`;

    const expression = `(function(){
  var maxDepth=${maxDepth};
  var handlerName=${JSON.stringify(handlerName)};
  var eventType=${JSON.stringify(eventType)};
  var extraPayload=${extraPayloadJson};
  var target=${findElementJS};
  if(!target)return{success:false,error:${notFoundMsg}};
  var fk=Object.keys(target).find(function(k){return k.startsWith('__reactFiber$');});
  if(!fk)return{success:false,error:'Element found but no React fiber attached. Tag: '+target.tagName,elementTag:target.tagName};
  var fiber=target[fk];
  var depth=0;var cur=fiber;
  while(cur&&depth<maxDepth){
    var props=cur.memoizedProps;
    if(props&&typeof props[handlerName]==='function'){
      var rect=target.getBoundingClientRect();
      var evt=Object.assign({type:eventType,clientX:rect.left+rect.width/2,clientY:rect.top+rect.height/2,pageX:rect.left+rect.width/2,pageY:rect.top+rect.height/2,bubbles:true,cancelable:true,preventDefault:function(){},stopPropagation:function(){},nativeEvent:{}},extraPayload);
      try{props[handlerName](evt);}catch(e){return{success:false,error:'Handler threw: '+String(e&&e.message||e),foundAt:depth,elementTag:target.tagName};}
      return{success:true,foundAt:depth,elementTag:target.tagName,handlerName:handlerName,textSnippet:(target.textContent||'').trim().substring(0,60)};
    }
    cur=cur.return;depth++;
  }
  return{success:false,error:'No '+handlerName+' found in fiber tree (searched '+depth+' levels). Try increasing maxFiberDepth.',elementTag:target.tagName,fiberDepthSearched:depth};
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
