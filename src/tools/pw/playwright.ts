import { PlaywrightController, isPlaywrightBootstrapError } from '../../playwright/controller.js';
import { getChromeDevToolsBridge } from '../../webview/chromeDevTools.js';

const controller = PlaywrightController.getInstance();

function getErrorMessage(error: unknown): string {
  if (error instanceof Error) {
    return error.message;
  }
  if (typeof error === 'string') {
    return error;
  }
  return 'Playwright WebView request failed';
}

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

async function buildPwFailureResult(error: unknown, packageName?: string): Promise<object> {
  const result: Record<string, unknown> = {
    success: false,
    error: getErrorMessage(error)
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
        'CSP (Content-Security-Policy) in this WebView blocks unsafe-eval, which prevents the '
        + 'Playwright automation engine from being injected. '
        + 'All pw_* tools require eval access. Options: '
        + '(1) Disable CSP for debug builds: allow unsafe-eval in the Content-Security-Policy, '
        + '(2) Use ui_* native tools or ui_webview CDP commands instead. '
        + 'Run ui_webview connect then pw_getPageInfo to confirm current page URL/title without eval.';
      result.troubleshooting = [
        'pw_getPageInfo — get URL/title without eval (works even with CSP)',
        'ui_webview evaluate — basic CDP eval (may also be blocked by strict CSP)',
        'ui_findElements with webview:true and css selector — uses DOM.querySelectorAll, not eval',
        'Remove or relax the CSP unsafe-eval restriction in the app for debug/test builds'
      ];
      if (cspInfo.directive) {
        result.cspDirective = cspInfo.directive;
      }
    } else {
      result.hint = 'Playwright RPC timeout: the injected automation engine did not respond in time. Common causes: '
        + '(1) WebView is not visible or lost its connection, '
        + '(2) Heavy JavaScript workload. '
        + 'Steps to fix: run ui_webview connect to re-establish the session, then retry. '
        + 'You can also increase the timeout with the timeoutMs parameter (default: 30000ms).';
      result.troubleshooting = [
        'ui_webview list — verify a debuggable WebView is available',
        'ui_webview connect — re-establish WebView CDP session',
        'Increase timeoutMs parameter to 60000 or more for slow pages'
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

function buildEmptyReactTreeResult(args: PwGetReactTreeArgs, warning: string, details?: Record<string, unknown>): object {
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
        webViewDetected: false
      },
      warning,
      ...(details ? { details } : {})
    }
  };
}

export const pwClickTool = {
  name: 'pw_click',
  description: `Playwright-style click via injected WebView automation engine.

When reactClick is true, the tool first resolves the React fiber tree from the DOM element
and invokes memoizedProps.onClick() directly, bypassing React 18+ event delegation. Falls
back to standard DOM dispatch if no React handler is found.

When verifyAction is true, the response includes a verification object indicating whether
a React commit and/or DOM mutation occurred after the click.`,
  inputSchema: {
    type: 'object' as const,
    properties: {
      selector: { type: 'string', description: 'Playwright-style selector' },
      timeout: { type: 'number', description: 'Playwright operation timeout in milliseconds (default: per-browser default)' },
      timeoutMs: { type: 'number', description: 'CDP RPC timeout in milliseconds — how long to wait for the injected script to respond (default: 30000). Increase when WebView or page is slow to respond.' },
      reactClick: { type: 'boolean', description: 'When true, resolve React fiber and invoke onClick from memoizedProps directly, bypassing DOM event delegation. Falls back to standard DOM click if no handler found. (default: false)' },
      verifyAction: { type: 'boolean', description: 'When true, capture commit counter and DOM mutation state before/after click to verify whether the action had an effect. (default: false)' },
      packageName: { type: 'string', description: 'Optional package name for explicit WebView selection' }
    },
    required: ['selector']
  }
};

export interface PwClickArgs {
  selector: string;
  timeout?: number;
  timeoutMs?: number;
  reactClick?: boolean;
  verifyAction?: boolean;
  packageName?: string;
}

export async function executePwClick(args: PwClickArgs): Promise<object> {
  try {
    const response = await controller.request('click', {
      selector: args.selector,
      timeout: args.timeout,
      reactClick: args.reactClick,
      verifyAction: args.verifyAction,
      packageName: args.packageName
    }, args.timeoutMs);
    return response;
  } catch (error: unknown) {
    return await buildPwFailureResult(error, args.packageName);
  }
}

export const pwFillTool = {
  name: 'pw_fill',
  description: 'Playwright-style fill via injected WebView automation engine.',
  inputSchema: {
    type: 'object' as const,
    properties: {
      selector: { type: 'string', description: 'Playwright-style selector' },
      value: { type: 'string', description: 'Value to fill' },
      timeout: { type: 'number', description: 'Playwright operation timeout in milliseconds' },
      timeoutMs: { type: 'number', description: 'CDP RPC timeout in milliseconds (default: 30000). Increase when WebView or page is slow to respond.' },
      packageName: { type: 'string', description: 'Optional package name for explicit WebView selection' }
    },
    required: ['selector', 'value']
  }
};

export interface PwFillArgs {
  selector: string;
  value: string;
  timeout?: number;
  timeoutMs?: number;
  packageName?: string;
}

export async function executePwFill(args: PwFillArgs): Promise<object> {
  try {
    const response = await controller.request('fill', { selector: args.selector, value: args.value, timeout: args.timeout, packageName: args.packageName }, args.timeoutMs);
    return response;
  } catch (error: unknown) {
    return await buildPwFailureResult(error, args.packageName);
  }
}

export const pwPressTool = {
  name: 'pw_press',
  description: 'Playwright-style press via injected WebView automation engine.',
  inputSchema: {
    type: 'object' as const,
    properties: {
      selector: { type: 'string', description: 'Playwright-style selector' },
      key: { type: 'string', description: 'Keyboard key' },
      timeout: { type: 'number', description: 'Playwright operation timeout in milliseconds' },
      timeoutMs: { type: 'number', description: 'CDP RPC timeout in milliseconds (default: 30000). Increase when WebView or page is slow to respond.' },
      packageName: { type: 'string', description: 'Optional package name for explicit WebView selection' }
    },
    required: ['key']
  }
};

export interface PwPressArgs {
  selector?: string;
  key: string;
  timeout?: number;
  timeoutMs?: number;
  packageName?: string;
}

export async function executePwPress(args: PwPressArgs): Promise<object> {
  try {
    const response = await controller.request('press', { selector: args.selector, key: args.key, timeout: args.timeout, packageName: args.packageName }, args.timeoutMs);
    return response;
  } catch (error: unknown) {
    return await buildPwFailureResult(error, args.packageName);
  }
}

export const pwWaitForSelectorTool = {
  name: 'pw_waitForSelector',
  description: 'Playwright-style waitForSelector via injected WebView automation engine.',
  inputSchema: {
    type: 'object' as const,
    properties: {
      selector: { type: 'string', description: 'Playwright-style selector' },
      timeout: { type: 'number', description: 'Playwright operation timeout in milliseconds' },
      timeoutMs: { type: 'number', description: 'CDP RPC timeout in milliseconds (default: 30000). Increase when WebView or page is slow to respond.' },
      state: { type: 'string', description: 'attached or visible' },
      packageName: { type: 'string', description: 'Optional package name for explicit WebView selection' }
    },
    required: ['selector']
  }
};

export interface PwWaitForSelectorArgs {
  selector: string;
  timeout?: number;
  timeoutMs?: number;
  state?: string;
  packageName?: string;
}

export async function executePwWaitForSelector(args: PwWaitForSelectorArgs): Promise<object> {
  try {
    const response = await controller.request('waitForSelector', { selector: args.selector, timeout: args.timeout, state: args.state, packageName: args.packageName }, args.timeoutMs);
    return response;
  } catch (error: unknown) {
    return await buildPwFailureResult(error, args.packageName);
  }
}

export const pwQuerySelectorTool = {
  name: 'pw_querySelector',
  description: 'Playwright-style querySelector via injected WebView automation engine.',
  inputSchema: {
    type: 'object' as const,
    properties: {
      selector: { type: 'string', description: 'Playwright-style selector' },
      timeoutMs: { type: 'number', description: 'CDP RPC timeout in milliseconds (default: 30000).' },
      packageName: { type: 'string', description: 'Optional package name for explicit WebView selection' }
    },
    required: ['selector']
  }
};

export interface PwQuerySelectorArgs {
  selector: string;
  timeoutMs?: number;
  packageName?: string;
}

export async function executePwQuerySelector(args: PwQuerySelectorArgs): Promise<object> {
  try {
    const response = await controller.request('querySelector', { selector: args.selector, packageName: args.packageName }, args.timeoutMs);
    return response;
  } catch (error: unknown) {
    return await buildPwFailureResult(error, args.packageName);
  }
}

export const pwQuerySelectorAllTool = {
  name: 'pw_querySelectorAll',
  description: 'Playwright-style querySelectorAll via injected WebView automation engine.',
  inputSchema: {
    type: 'object' as const,
    properties: {
      selector: { type: 'string', description: 'Playwright-style selector' },
      timeoutMs: { type: 'number', description: 'CDP RPC timeout in milliseconds (default: 30000).' },
      packageName: { type: 'string', description: 'Optional package name for explicit WebView selection' }
    },
    required: ['selector']
  }
};

export interface PwQuerySelectorAllArgs {
  selector: string;
  timeoutMs?: number;
  packageName?: string;
}

export async function executePwQuerySelectorAll(args: PwQuerySelectorAllArgs): Promise<object> {
  try {
    const response = await controller.request('querySelectorAll', { selector: args.selector, packageName: args.packageName }, args.timeoutMs);
    return response;
  } catch (error: unknown) {
    return await buildPwFailureResult(error, args.packageName);
  }
}

export const pwEvalTool = {
  name: 'pw_eval',
  description: `Playwright-style evaluate via injected WebView automation engine.

Multi-statement expressions and those containing variable declarations (var/let/const) or
return statements are automatically wrapped in an IIFE unless already an IIFE.

DOM collections (NodeList, HTMLCollection) and Elements are auto-serialized to structured
objects instead of returning empty {}. The response includes a resultType field indicating
the type of the evaluated value (e.g. 'string', 'number', 'array', 'Element', 'NodeList').`,
  inputSchema: {
    type: 'object' as const,
    properties: {
      expression: { type: 'string', description: 'JavaScript expression to evaluate. Single-expression values are passed as-is; multi-statement or declaration-containing code is auto-wrapped in an IIFE.' },
      timeoutMs: { type: 'number', description: 'CDP RPC timeout in milliseconds (default: 30000). Increase for scripts that produce results slowly.' },
      packageName: { type: 'string', description: 'Optional package name for explicit WebView selection' }
    },
    required: ['expression']
  }
};

export interface PwEvalArgs {
  expression: string;
  timeoutMs?: number;
  packageName?: string;
}

function shouldWrapInIIFE(expression: string): boolean {
  const trimmed = expression.trim();
  // Already an IIFE
  if (/^\(\s*(function|async\s+function|\()/.test(trimmed) || /^\(\s*async\s*\(/.test(trimmed)) {
    return false;
  }
  // Contains statement-level constructs that require a block scope
  if (/^(var|let|const|function|class|if|for|while|do|switch|try|return|throw)\b/.test(trimmed)) {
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

export async function executePwEval(args: PwEvalArgs): Promise<object> {
  try {
    const innerExpression = shouldWrapInIIFE(args.expression)
      ? `(function(){${args.expression}})()`
      : args.expression;

    // Wrap in try/catch so JS exceptions are returned as values instead of being lost
    const expression = `(function(){try{return(${innerExpression});}catch(__e){return${JSON.stringify(MCP_EVAL_ERROR_SENTINEL)}+String(__e&&__e.message?__e.message:__e)+'\\n---STACK---\\n'+String(__e&&__e.stack?__e.stack.substring(0,600):'');}})()`;
    const response = await controller.request('evaluate', { expression, packageName: args.packageName }, args.timeoutMs);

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
          ...(errorStack ? { stack: errorStack } : {})
        }
      };
    }
    return response;
  } catch (error: unknown) {
    const baseResult = await buildPwFailureResult(error, args.packageName) as Record<string, unknown>;

    // For non-bootstrap errors (e.g. script evaluation timeout, CDP disconnect),
    // gather WebView accessibility diagnostics to help the caller debug the issue.
    if (!isPlaywrightBootstrapError(error)) {
      try {
        const bridge = getChromeDevToolsBridge();
        const webviews = await bridge.listWebViews();
        const wvSummary = webviews.map(wv => ({
          packageName: wv.packageName,
          title: wv.title,
          url: wv.url
        }));
        baseResult.diagnostics = {
          availableWebViews: wvSummary,
          hint: wvSummary.length === 0
            ? 'No debuggable WebViews found. Ensure WebView.setWebContentsDebuggingEnabled(true) is called and the WebView screen is visible.'
            : `${wvSummary.length} WebView(s) available. The script may have timed out or thrown an unhandled exception.`
        };
      } catch {
        // Diagnostic fetch failed — include a minimal hint instead
        baseResult.diagnostics = {
          hint: 'Could not enumerate WebViews. Check ADB connectivity and ensure the app is running.'
        };
      }

      if (error instanceof Error && /timeout/i.test(error.message)) {
        try {
          const pageInfo = await controller.request('evaluate', {
            expression: `(() => ({ readyState: document.readyState, title: document.title || '', url: location.href || '' }))()`,
            packageName: args.packageName
          }, 5000);
          const info = (pageInfo as unknown as Record<string, unknown>).result as Record<string, unknown> | undefined;
          baseResult.domState = info?.value;
        } catch {
          baseResult.domState = { unavailable: true };
        }
      }
    }

    return baseResult;
  }
}

export const pwGetTextTool = {
  name: 'pw_getText',
  description: `Playwright-style getText via injected WebView automation engine.

By default returns el.innerText (plain text). With structured: true, returns el.innerHTML
preserving DOM structure. Use maxLength to truncate long content (response includes
truncated: true when truncation occurred). Use startAfter to skip content before a
given substring (useful for extracting a section from a long page).`,
  inputSchema: {
    type: 'object' as const,
    properties: {
      selector: { type: 'string', description: 'Playwright-style selector (default: body)' },
      structured: { type: 'boolean', description: 'When true, return innerHTML instead of innerText to preserve DOM structure (default: false)' },
      maxLength: { type: 'number', description: 'Maximum character length of returned text. If exceeded, the text is truncated and truncated: true is set in the response.' },
      startAfter: { type: 'string', description: 'When set, the returned text starts from the first occurrence of this substring (exclusive). Useful for skipping headers and focusing on a section.' },
      timeoutMs: { type: 'number', description: 'CDP RPC timeout in milliseconds (default: 30000).' },
      packageName: { type: 'string', description: 'Optional package name for explicit WebView selection' }
    },
    required: []
  }
};

export interface PwGetTextArgs {
  selector?: string;
  structured?: boolean;
  maxLength?: number;
  startAfter?: string;
  timeoutMs?: number;
  packageName?: string;
}

export async function executePwGetText(args: PwGetTextArgs): Promise<object> {
  try {
    const response = await controller.request('getText', {
      selector: args.selector || 'body',
      structured: args.structured,
      maxLength: args.startAfter ? undefined : args.maxLength, // fetch full text when startAfter is set
      packageName: args.packageName
    }, args.timeoutMs);

    // Post-process: apply startAfter and maxLength at Node.js level
    if (args.startAfter) {
      const rec = response as unknown as Record<string, unknown>;
      const result = rec?.result as Record<string, unknown> | undefined;
      if (result && typeof result.text === 'string') {
        const idx = result.text.indexOf(args.startAfter);
        let sliced = idx >= 0 ? result.text.slice(idx + args.startAfter.length) : result.text;
        const truncated = args.maxLength && sliced.length > args.maxLength;
        if (truncated) sliced = sliced.slice(0, args.maxLength);
        return { ...rec, result: { ...result, text: sliced, truncated: !!truncated, startAfterApplied: idx >= 0 } };
      }
    }

    return response;
  } catch (error: unknown) {
    return await buildPwFailureResult(error, args.packageName);
  }
}

export const pwSetValueTool = {
  name: 'pw_setValue',
  description: 'Playwright-style setValue via injected WebView automation engine.',
  inputSchema: {
    type: 'object' as const,
    properties: {
      selector: { type: 'string', description: 'Playwright-style selector' },
      value: { type: 'string', description: 'Value to set' },
      timeout: { type: 'number', description: 'Playwright operation timeout in milliseconds' },
      timeoutMs: { type: 'number', description: 'CDP RPC timeout in milliseconds (default: 30000).' },
      packageName: { type: 'string', description: 'Optional package name for explicit WebView selection' }
    },
    required: ['selector', 'value']
  }
};

export interface PwSetValueArgs {
  selector: string;
  value: string;
  timeout?: number;
  timeoutMs?: number;
  packageName?: string;
}

export async function executePwSetValue(args: PwSetValueArgs): Promise<object> {
  try {
    const response = await controller.request('setValue', { selector: args.selector, value: args.value, timeout: args.timeout, packageName: args.packageName }, args.timeoutMs);
    return response;
  } catch (error: unknown) {
    return await buildPwFailureResult(error, args.packageName);
  }
}

export const pwGetReactTreeTool = {
  name: 'pw_getReactTree',
  description: 'Get React component tree via injected WebView automation engine.',
  inputSchema: {
    type: 'object' as const,
    properties: {
      maxDepth: { type: 'number', description: 'Maximum depth to traverse' },
      timeoutMs: { type: 'number', description: 'CDP RPC timeout in milliseconds for the tree fetch (default: 30000). Increase for large trees or slow WebViews.' },
      packageName: { type: 'string', description: 'Optional package name for explicit WebView selection' }
    },
    required: []
  }
};

export interface PwGetReactTreeArgs {
  maxDepth?: number;
  timeoutMs?: number;
  packageName?: string;
}

export async function executePwGetReactTree(args: PwGetReactTreeArgs): Promise<object> {
  try {
    const preflight = await controller.request('evaluate', {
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
      packageName: args.packageName
    }, 8000);

    const preflightValue = ((preflight as { result?: { value?: unknown } }).result?.value || {}) as {
      hasHook?: boolean;
      rendererCount?: number;
      hasRootEl?: boolean;
    };

    if (!preflightValue.hasHook || !preflightValue.rendererCount || preflightValue.rendererCount < 1) {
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
            webViewDetected: true
          },
          warning: 'React hook not available in current WebView context. Returning empty tree (fast-fail).'
        }
      };
    }

    const response = await controller.request('getReactTree', { maxDepth: args.maxDepth, packageName: args.packageName }, args.timeoutMs);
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
          hint: getBootstrapHint(error, args.packageName)
        }
      );
    }

    return await buildPwFailureResult(error, args.packageName);
  }
}

export const pwSelectReactComponentTool = {
  name: 'pw_selectReactComponent',
  description: 'Select a React component via injected WebView automation engine.',
  inputSchema: {
    type: 'object' as const,
    properties: {
      query: { type: 'string', description: 'react=ComponentName[prop=value]' },
      timeoutMs: { type: 'number', description: 'CDP RPC timeout in milliseconds for the select operation (default: 30000).' },
      packageName: { type: 'string', description: 'Optional package name for explicit WebView selection' }
    },
    required: ['query']
  }
};

export interface PwSelectReactComponentArgs {
  query: string;
  timeoutMs?: number;
  packageName?: string;
}

export async function executePwSelectReactComponent(args: PwSelectReactComponentArgs): Promise<object> {
  try {
    // Preflight: verify React DevTools global hook is present (same check as pw_getReactTree)
    const preflight = await controller.request('evaluate', {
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
      packageName: args.packageName
    }, 6000) as { result?: { value?: { hasHook?: boolean; rendererCount?: number; hasRootEl?: boolean } } };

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
          hasRootEl: Boolean(env.hasRootEl)
        },
        error: 'React DevTools global hook (__REACT_DEVTOOLS_GLOBAL_HOOK__) not found or no renderer attached. pw_selectReactComponent requires a React app with the DevTools hook enabled (development build or explicitly installed hook).',
        hint: 'Make sure the WebView is running a development build of the React app. Production builds typically strip the DevTools hook. Alternatively try pw_querySelector with a CSS selector.'
      };
    }

    const response = await controller.request('selectReactComponent', { query: args.query, packageName: args.packageName }, args.timeoutMs);
    return response;
  } catch (error: unknown) {
    return await buildPwFailureResult(error, args.packageName);
  }
}

export const pwWaitForReactUpdateTool = {
  name: 'pw_waitForReactUpdate',
  description: 'Wait for React Fiber update via injected WebView automation engine.',
  inputSchema: {
    type: 'object' as const,
    properties: {
      timeout: { type: 'number', description: 'Maximum time in milliseconds to wait for a React Fiber update to occur (Playwright-side).' },
      timeoutMs: { type: 'number', description: 'CDP RPC timeout in milliseconds (default: 30000). Should be greater than timeout.' },
      packageName: { type: 'string', description: 'Optional package name for explicit WebView selection' }
    },
    required: []
  }
};

export interface PwWaitForReactUpdateArgs {
  timeout?: number;
  timeoutMs?: number;
  packageName?: string;
}

export async function executePwWaitForReactUpdate(args: PwWaitForReactUpdateArgs): Promise<object> {
  try {
    const response = await controller.request('waitForReactUpdate', { timeout: args.timeout, packageName: args.packageName }, args.timeoutMs);
    return response;
  } catch (error: unknown) {
    return await buildPwFailureResult(error, args.packageName);
  }
}

// --- pw_reactClick ---

export const pwReactClickTool = {
  name: 'pw_reactClick',
  description: `Click a React component by resolving its fiber tree and invoking the handler from memoizedProps directly.

Unlike pw_click, this tool ONLY uses the React fiber path — no DOM events are dispatched.
This is the recommended approach for React 18+ apps where synthetic MouseEvent dispatch
does not propagate through React's event delegation on the root container.

The tool walks up the fiber tree from the matched DOM element to find the nearest
handler in memoizedProps and calls it with a synthetic event object.

Supports finding elements by CSS selector (selector) or by visible text content (textContent).
Use eventType to trigger onClick (default), onContextMenu, or onMouseDown.
Use maxFiberDepth to control how deep the fiber tree walk goes (default: 15).

Returns success, foundAt (fiber depth), elementTag, and handlerName.`,
  inputSchema: {
    type: 'object' as const,
    properties: {
      selector: { type: 'string', description: 'CSS selector to find the target element. Either selector or textContent is required.' },
      textContent: { type: 'string', description: 'Find the most specific element whose textContent contains this string. Preferred over selector for React components that lack stable CSS classes.' },
      eventType: { type: 'string', enum: ['click', 'contextmenu', 'mousedown'], description: 'Which React event handler to invoke: onClick (default), onContextMenu, or onMouseDown.' },
      maxFiberDepth: { type: 'number', description: 'How many levels up the React fiber tree to search for the handler (default: 15).' },
      payload: { type: 'object', description: 'Additional synthetic event properties to merge (e.g. { clientX: 100, clientY: 200 }).' },
      timeout: { type: 'number', description: 'Timeout in milliseconds to wait for element visibility when using selector (default: 30000)' },
      timeoutMs: { type: 'number', description: 'CDP RPC timeout in milliseconds (default: 30000)' },
      packageName: { type: 'string', description: 'Optional package name for explicit WebView selection' }
    },
    required: []
  }
};

export interface PwReactClickArgs {
  selector?: string;
  textContent?: string;
  eventType?: 'click' | 'contextmenu' | 'mousedown';
  maxFiberDepth?: number;
  payload?: Record<string, unknown>;
  timeout?: number;
  timeoutMs?: number;
  packageName?: string;
}

export async function executePwReactClick(args: PwReactClickArgs): Promise<object> {
  // Fast path: delegate to engine's built-in reactClick when only basic selector is used
  if (args.selector && !args.textContent && !args.eventType && !args.maxFiberDepth && !args.payload) {
    try {
      const response = await controller.request('reactClick', {
        selector: args.selector,
        timeout: args.timeout,
        packageName: args.packageName
      }, args.timeoutMs);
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
  const handlerName = eventType === 'contextmenu' ? 'onContextMenu' : eventType === 'mousedown' ? 'onMouseDown' : 'onClick';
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
    const response = await controller.request('evaluate', { expression, packageName: args.packageName }, args.timeoutMs);
    return response;
  } catch (error: unknown) {
    return await buildPwFailureResult(error, args.packageName);
  }
}

// --- pw_getReactFiberKey ---

export const pwGetReactFiberKeyTool = {
  name: 'pw_getReactFiberKey',
  description: `Auto-discover the React internal fiber key prefix used in the current WebView.

React attaches internal properties like __reactProps$<key> and __reactFiber$<key> to DOM
elements, where <key> is a random string that changes on every app rebuild/reinstall.

This tool inspects the first child of #root (or document.body) and returns:
- keys: all React-internal property keys found on the element
- fiberKeyPrefix: the shared random suffix (e.g. "abc123def") that can be used with pw_eval

One call replaces the manual pw_eval discovery pattern.`,
  inputSchema: {
    type: 'object' as const,
    properties: {
      timeoutMs: { type: 'number', description: 'CDP RPC timeout in milliseconds (default: 30000)' },
      packageName: { type: 'string', description: 'Optional package name for explicit WebView selection' }
    },
    required: []
  }
};

export interface PwGetReactFiberKeyArgs {
  timeoutMs?: number;
  packageName?: string;
}

export async function executePwGetReactFiberKey(args: PwGetReactFiberKeyArgs): Promise<object> {
  try {
    const response = await controller.request('getReactFiberKey', {
      packageName: args.packageName
    }, args.timeoutMs);
    return response;
  } catch (error: unknown) {
    return await buildPwFailureResult(error, args.packageName);
  }
}

// --- pw_poll_eval ---

export const pwPollEvalTool = {
  name: 'pw_poll_eval',
  description: 'Run pw_eval repeatedly until stop condition is met or maxIterations is reached.',
  inputSchema: {
    type: 'object' as const,
    properties: {
      expression: { type: 'string', description: 'JavaScript expression executed in each iteration.' },
      stopCondition: { type: 'string', description: 'JavaScript boolean expression evaluated with local variable `result` from current iteration.' },
      maxIterations: { type: 'number', description: 'Maximum number of polling iterations.' },
      intervalMs: { type: 'number', description: 'Delay between iterations in milliseconds.' },
      returnAll: { type: 'boolean', description: 'When true, return all iteration results; otherwise only the last one.' },
      timeoutMs: { type: 'number', description: 'Per-iteration RPC timeout for evaluate (default: 30000).' },
      packageName: { type: 'string', description: 'Optional package name for explicit WebView selection.' }
    },
    required: ['expression', 'stopCondition', 'maxIterations', 'intervalMs']
  }
};

export interface PwPollEvalArgs {
  expression: string;
  stopCondition: string;
  maxIterations: number;
  intervalMs: number;
  returnAll?: boolean;
  timeoutMs?: number;
  packageName?: string;
}

export async function executePwPollEval(args: PwPollEvalArgs): Promise<object> {
  const results: string[] = [];
  const maxIterations = Math.max(1, Math.floor(args.maxIterations));
  const intervalMs = Math.max(0, Math.floor(args.intervalMs));
  const perEvalTimeout = args.timeoutMs ?? 30000;

  for (let i = 0; i < maxIterations; i++) {
    try {
      const wrappedExpr = shouldWrapInIIFE(args.expression)
        ? `(function(){${args.expression}})()`
        : args.expression;
      const evalResponse = await controller.request(
        'evaluate',
        { expression: wrappedExpr, packageName: args.packageName },
        perEvalTimeout
      );

      const evalRec = evalResponse as unknown as Record<string, unknown>;
      const evalResult = evalRec.result as Record<string, unknown> | undefined;
      const current = evalResult?.value;
      const currentString = typeof current === 'string' ? current : JSON.stringify(current ?? null);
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
        perEvalTimeout
      );
      const stopRec = stopResponse as unknown as Record<string, unknown>;
      const stopValue = (stopRec.result as Record<string, unknown> | undefined)?.value;
      const stopped = stopValue === true;

      if (stopped) {
        return {
          success: true,
          results: args.returnAll ? results : results.slice(-1),
          iterations: i + 1,
          stopped: true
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
        stopped: false
      };
    }
  }

  return {
    success: true,
    results: args.returnAll ? results : results.slice(-1),
    iterations: maxIterations,
    stopped: false
  };
}

// --- pw_wait_for_text_change ---

export const pwWaitForTextChangeTool = {
  name: 'pw_wait_for_text_change',
  description: 'Wait until element text matches contains/notContains conditions.',
  inputSchema: {
    type: 'object' as const,
    properties: {
      selector: { type: 'string', description: 'Target selector to observe text from (default: body).' },
      containsText: { type: 'string', description: 'Wait until text includes this string.' },
      notContainsText: { type: 'string', description: 'Wait until text no longer includes this string.' },
      timeoutMs: { type: 'number', description: 'Maximum waiting time in milliseconds.' },
      pollIntervalMs: { type: 'number', description: 'Polling interval in milliseconds (default: 3000).' },
      packageName: { type: 'string', description: 'Optional package name for explicit WebView selection.' }
    },
    required: ['timeoutMs']
  }
};

export interface PwWaitForTextChangeArgs {
  selector?: string;
  containsText?: string;
  notContainsText?: string;
  timeoutMs: number;
  pollIntervalMs?: number;
  packageName?: string;
}

export async function executePwWaitForTextChange(args: PwWaitForTextChangeArgs): Promise<object> {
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
      const response = await controller.request('evaluate', { expression: expr, packageName: args.packageName }, Math.min(30000, timeoutMs));
      const rec = response as unknown as Record<string, unknown>;
      const val = (rec.result as Record<string, unknown> | undefined)?.value;
      currentText = typeof val === 'string' ? val : String(val ?? '');

      const containsOk = args.containsText ? currentText.includes(args.containsText) : true;
      const notContainsOk = args.notContainsText ? !currentText.includes(args.notContainsText) : true;
      if (containsOk && notContainsOk) {
        return {
          success: true,
          matched: true,
          elapsedMs: Date.now() - start,
          currentText
        };
      }
    } catch (error: unknown) {
      return {
        success: false,
        error: error instanceof Error ? error.message : 'pw_wait_for_text_change failed',
        matched: false,
        elapsedMs: Date.now() - start,
        currentText
      };
    }

    await new Promise((resolve) => setTimeout(resolve, pollIntervalMs));
  }

  return {
    success: true,
    matched: false,
    elapsedMs: Date.now() - start,
    currentText
  };
}

// --- pw_react_set_input ---

export const pwReactSetInputTool = {
  name: 'pw_react_set_input',
  description: 'Set value in React controlled input using native setter and dispatch input/change events.',
  inputSchema: {
    type: 'object' as const,
    properties: {
      selector: { type: 'string', description: 'Input selector.' },
      value: { type: 'string', description: 'Value to set.' },
      events: { type: 'array', items: { type: 'string' }, description: 'Events to dispatch after set (default: input, change).' },
      timeoutMs: { type: 'number', description: 'CDP RPC timeout (default: 30000).' },
      packageName: { type: 'string', description: 'Optional package name for explicit WebView selection.' }
    },
    required: ['selector', 'value']
  }
};

export interface PwReactSetInputArgs {
  selector: string;
  value: string;
  events?: string[];
  timeoutMs?: number;
  packageName?: string;
}

export async function executePwReactSetInput(args: PwReactSetInputArgs): Promise<object> {
  const events = Array.isArray(args.events) && args.events.length > 0 ? args.events : ['input', 'change'];
  const expression = `(function(){
    var input = document.querySelector(${JSON.stringify(args.selector)});
    if (!input) return { success:false, error:'Input not found for selector: ' + ${JSON.stringify(args.selector)} };
    var proto = Object.getPrototypeOf(input);
    var desc = Object.getOwnPropertyDescriptor(proto, 'value') || Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value') || Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, 'value');
    if (!desc || typeof desc.set !== 'function') {
      input.value = ${JSON.stringify(args.value)};
    } else {
      desc.set.call(input, ${JSON.stringify(args.value)});
    }
    ${JSON.stringify(events)}.forEach(function(ev){ input.dispatchEvent(new Event(ev, { bubbles:true })); });
    return { success:true, finalValue: input.value };
  })()`;

  try {
    const response = await controller.request('evaluate', { expression, packageName: args.packageName }, args.timeoutMs);
    return response;
  } catch (error: unknown) {
    return await buildPwFailureResult(error, args.packageName);
  }
}

// --- pw_health_check ---

export const pwHealthCheckTool = {
  name: 'pw_health_check',
  description: 'Check WebView and page responsiveness health.',
  inputSchema: {
    type: 'object' as const,
    properties: {
      packageName: { type: 'string', description: 'Optional package name for explicit WebView selection.' },
      timeoutMs: { type: 'number', description: 'RPC timeout in milliseconds (default: 30000).' }
    },
    required: []
  }
};

export interface PwHealthCheckArgs {
  packageName?: string;
  timeoutMs?: number;
}

export async function executePwHealthCheck(args: PwHealthCheckArgs): Promise<object> {
  const startedAt = Date.now();
  const expression = `(() => ({
    pageLoaded: !!document && !!document.body,
    hasReact: !!window.__REACT_DEVTOOLS_GLOBAL_HOOK__ || !!document.querySelector('[data-reactroot], #root'),
    domReady: document.readyState === 'interactive' || document.readyState === 'complete',
    title: document.title || '',
    url: location.href || ''
  }))()`;

  try {
    const response = await controller.request('evaluate', { expression, packageName: args.packageName }, args.timeoutMs);
    const rec = response as unknown as Record<string, unknown>;
    const result = (rec.result as Record<string, unknown> | undefined)?.value as Record<string, unknown> | undefined;
    return {
      success: true,
      pageLoaded: !!result?.pageLoaded,
      hasReact: !!result?.hasReact,
      domReady: !!result?.domReady,
      lastResponseMs: Date.now() - startedAt,
      title: result?.title,
      url: result?.url
    };
  } catch (error: unknown) {
    return {
      success: false,
      pageLoaded: false,
      hasReact: false,
      domReady: false,
      lastResponseMs: Date.now() - startedAt,
      error: error instanceof Error ? error.message : 'pw_health_check failed'
    };
  }
}

// --- pw_find_interactive ---

export const pwFindInteractiveTool = {
  name: 'pw_find_interactive',
  description: 'Find interactive elements with optional React handler metadata.',
  inputSchema: {
    type: 'object' as const,
    properties: {
      filter: { type: 'string', enum: ['buttons', 'inputs', 'links', 'context-menu-targets', 'all'], description: 'Filter interactive element type (default: all).' },
      timeoutMs: { type: 'number', description: 'CDP RPC timeout in milliseconds (default: 30000).' },
      packageName: { type: 'string', description: 'Optional package name for explicit WebView selection.' }
    },
    required: []
  }
};

export interface PwFindInteractiveArgs {
  filter?: 'buttons' | 'inputs' | 'links' | 'context-menu-targets' | 'all';
  timeoutMs?: number;
  packageName?: string;
}

export async function executePwFindInteractive(args: PwFindInteractiveArgs): Promise<object> {
  const filter = args.filter || 'all';
  const expression = `(function(){
    function cssPath(el){
      if (!(el instanceof Element)) return '';
      var path=[]; while(el && el.nodeType===1 && path.length<5){
        var sel=el.nodeName.toLowerCase();
        if(el.id){ sel += '#' + el.id; path.unshift(sel); break; }
        var cls=(el.className && typeof el.className==='string') ? el.className.trim().split(/\s+/).slice(0,2).join('.') : '';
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
    const response = await controller.request('evaluate', { expression, packageName: args.packageName }, args.timeoutMs);
    return response;
  } catch (error: unknown) {
    return await buildPwFailureResult(error, args.packageName);
  }
}

// --- pw_dump_react_tree (alias) ---

export const pwDumpReactTreeTool = {
  name: 'pw_dump_react_tree',
  description: 'Alias for React tree dump with optional rootSelector/maxDepth/includeProps. Returns a readable tree summary.',
  inputSchema: {
    type: 'object' as const,
    properties: {
      rootSelector: { type: 'string', description: 'Optional root selector (currently informational; traversal starts from detected React roots).' },
      maxDepth: { type: 'number', description: 'Maximum depth to traverse (default: 10).' },
      includeProps: { type: 'array', items: { type: 'string' }, description: 'Optional list of props names to include in textual output.' },
      timeoutMs: { type: 'number', description: 'CDP RPC timeout in milliseconds (default: 30000).' },
      packageName: { type: 'string', description: 'Optional package name for explicit WebView selection.' }
    },
    required: []
  }
};

export interface PwDumpReactTreeArgs {
  rootSelector?: string;
  maxDepth?: number;
  includeProps?: string[];
  timeoutMs?: number;
  packageName?: string;
}

function renderReactTreeText(roots: unknown, includeProps?: string[]): string {
  const lines: string[] = [];
  const wanted = Array.isArray(includeProps) ? includeProps : [];

  const visit = (node: Record<string, unknown>, depth: number): void => {
    const name = String(node.componentName || node.name || node.type || 'Unknown');
    const id = node.id ? `#${String(node.id)}` : '';
    let propsPart = '';
    if (wanted.length > 0 && node.props && typeof node.props === 'object') {
      const props = node.props as Record<string, unknown>;
      const picked = wanted
        .filter((k) => typeof props[k] !== 'undefined')
        .map((k) => `${k}=${JSON.stringify(props[k])}`);
      if (picked.length > 0) propsPart = ` { ${picked.join(', ')} }`;
    }
    lines.push(`${'  '.repeat(depth)}- ${name}${id}${propsPart}`);

    const children = Array.isArray(node.children) ? node.children : [];
    for (const child of children) {
      if (child && typeof child === 'object') {
        visit(child as Record<string, unknown>, depth + 1);
      }
    }
  };

  if (Array.isArray(roots)) {
    for (const root of roots) {
      if (root && typeof root === 'object') {
        visit(root as Record<string, unknown>, 0);
      }
    }
  }

  return lines.join('\n');
}

export async function executePwDumpReactTree(args: PwDumpReactTreeArgs): Promise<object> {
  const base = await executePwGetReactTree({
    maxDepth: args.maxDepth,
    timeoutMs: args.timeoutMs,
    packageName: args.packageName
  });

  const rec = base as Record<string, unknown>;
  const result = rec.result as Record<string, unknown> | undefined;
  const roots = result?.roots;
  const tree = renderReactTreeText(roots, args.includeProps);

  return {
    ...rec,
    result: {
      ...(result || {}),
      tree,
      rootSelector: args.rootSelector || '#root',
      includeProps: args.includeProps || []
    }
  };
}
