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
  description: 'Playwright-style click via injected WebView automation engine.',
  inputSchema: {
    type: 'object' as const,
    properties: {
      selector: { type: 'string', description: 'Playwright-style selector' },
      timeout: { type: 'number', description: 'Playwright operation timeout in milliseconds (default: per-browser default)' },
      timeoutMs: { type: 'number', description: 'CDP RPC timeout in milliseconds — how long to wait for the injected script to respond (default: 30000). Increase when WebView or page is slow to respond.' },
      packageName: { type: 'string', description: 'Optional package name for explicit WebView selection' }
    },
    required: ['selector']
  }
};

export interface PwClickArgs {
  selector: string;
  timeout?: number;
  timeoutMs?: number;
  packageName?: string;
}

export async function executePwClick(args: PwClickArgs): Promise<object> {
  try {
    const response = await controller.request('click', { selector: args.selector, timeout: args.timeout, packageName: args.packageName }, args.timeoutMs);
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
  description: 'Playwright-style evaluate via injected WebView automation engine. Multi-statement expressions and those containing variable declarations (var/let/const) or return statements are automatically wrapped in an IIFE ((function(){...})()) unless the expression already starts with one.',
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

export async function executePwEval(args: PwEvalArgs): Promise<object> {
  try {
    const expression = shouldWrapInIIFE(args.expression)
      ? `(function(){${args.expression}})()` 
      : args.expression;
    const response = await controller.request('evaluate', { expression, packageName: args.packageName }, args.timeoutMs);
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
    }

    return baseResult;
  }
}

export const pwGetTextTool = {
  name: 'pw_getText',
  description: 'Playwright-style getText via injected WebView automation engine.',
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

export interface PwGetTextArgs {
  selector: string;
  timeoutMs?: number;
  packageName?: string;
}

export async function executePwGetText(args: PwGetTextArgs): Promise<object> {
  try {
    const response = await controller.request('getText', { selector: args.selector, packageName: args.packageName }, args.timeoutMs);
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
