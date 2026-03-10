import { PlaywrightController, isPlaywrightBootstrapError } from '../../playwright/controller.js';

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

function buildPwFailureResult(error: unknown, packageName?: string): object {
  const result: Record<string, unknown> = {
    success: false,
    error: getErrorMessage(error)
  };

  const hint = getBootstrapHint(error, packageName);
  if (hint) {
    result.hint = hint;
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
      timeout: { type: 'number', description: 'Timeout in milliseconds' },
      packageName: { type: 'string', description: 'Optional package name for explicit WebView selection' }
    },
    required: ['selector']
  }
};

export interface PwClickArgs {
  selector: string;
  timeout?: number;
  packageName?: string;
}

export async function executePwClick(args: PwClickArgs): Promise<object> {
  try {
    const response = await controller.request('click', { selector: args.selector, timeout: args.timeout, packageName: args.packageName });
    return response;
  } catch (error: unknown) {
    return buildPwFailureResult(error, args.packageName);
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
      timeout: { type: 'number', description: 'Timeout in milliseconds' },
      packageName: { type: 'string', description: 'Optional package name for explicit WebView selection' }
    },
    required: ['selector', 'value']
  }
};

export interface PwFillArgs {
  selector: string;
  value: string;
  timeout?: number;
  packageName?: string;
}

export async function executePwFill(args: PwFillArgs): Promise<object> {
  try {
    const response = await controller.request('fill', { selector: args.selector, value: args.value, timeout: args.timeout, packageName: args.packageName });
    return response;
  } catch (error: unknown) {
    return buildPwFailureResult(error, args.packageName);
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
      timeout: { type: 'number', description: 'Timeout in milliseconds' },
      packageName: { type: 'string', description: 'Optional package name for explicit WebView selection' }
    },
    required: ['key']
  }
};

export interface PwPressArgs {
  selector?: string;
  key: string;
  timeout?: number;
  packageName?: string;
}

export async function executePwPress(args: PwPressArgs): Promise<object> {
  try {
    const response = await controller.request('press', { selector: args.selector, key: args.key, timeout: args.timeout, packageName: args.packageName });
    return response;
  } catch (error: unknown) {
    return buildPwFailureResult(error, args.packageName);
  }
}

export const pwWaitForSelectorTool = {
  name: 'pw_waitForSelector',
  description: 'Playwright-style waitForSelector via injected WebView automation engine.',
  inputSchema: {
    type: 'object' as const,
    properties: {
      selector: { type: 'string', description: 'Playwright-style selector' },
      timeout: { type: 'number', description: 'Timeout in milliseconds' },
      state: { type: 'string', description: 'attached or visible' },
      packageName: { type: 'string', description: 'Optional package name for explicit WebView selection' }
    },
    required: ['selector']
  }
};

export interface PwWaitForSelectorArgs {
  selector: string;
  timeout?: number;
  state?: string;
  packageName?: string;
}

export async function executePwWaitForSelector(args: PwWaitForSelectorArgs): Promise<object> {
  try {
    const response = await controller.request('waitForSelector', { selector: args.selector, timeout: args.timeout, state: args.state, packageName: args.packageName });
    return response;
  } catch (error: unknown) {
    return buildPwFailureResult(error, args.packageName);
  }
}

export const pwQuerySelectorTool = {
  name: 'pw_querySelector',
  description: 'Playwright-style querySelector via injected WebView automation engine.',
  inputSchema: {
    type: 'object' as const,
    properties: {
      selector: { type: 'string', description: 'Playwright-style selector' },
      packageName: { type: 'string', description: 'Optional package name for explicit WebView selection' }
    },
    required: ['selector']
  }
};

export interface PwQuerySelectorArgs {
  selector: string;
  packageName?: string;
}

export async function executePwQuerySelector(args: PwQuerySelectorArgs): Promise<object> {
  try {
    const response = await controller.request('querySelector', { selector: args.selector, packageName: args.packageName });
    return response;
  } catch (error: unknown) {
    return buildPwFailureResult(error, args.packageName);
  }
}

export const pwQuerySelectorAllTool = {
  name: 'pw_querySelectorAll',
  description: 'Playwright-style querySelectorAll via injected WebView automation engine.',
  inputSchema: {
    type: 'object' as const,
    properties: {
      selector: { type: 'string', description: 'Playwright-style selector' },
      packageName: { type: 'string', description: 'Optional package name for explicit WebView selection' }
    },
    required: ['selector']
  }
};

export interface PwQuerySelectorAllArgs {
  selector: string;
  packageName?: string;
}

export async function executePwQuerySelectorAll(args: PwQuerySelectorAllArgs): Promise<object> {
  try {
    const response = await controller.request('querySelectorAll', { selector: args.selector, packageName: args.packageName });
    return response;
  } catch (error: unknown) {
    return buildPwFailureResult(error, args.packageName);
  }
}

export const pwEvalTool = {
  name: 'pw_eval',
  description: 'Playwright-style evaluate via injected WebView automation engine.',
  inputSchema: {
    type: 'object' as const,
    properties: {
      expression: { type: 'string', description: 'JavaScript expression to evaluate' },
      packageName: { type: 'string', description: 'Optional package name for explicit WebView selection' }
    },
    required: ['expression']
  }
};

export interface PwEvalArgs {
  expression: string;
  packageName?: string;
}

export async function executePwEval(args: PwEvalArgs): Promise<object> {
  try {
    const response = await controller.request('evaluate', { expression: args.expression, packageName: args.packageName });
    return response;
  } catch (error: unknown) {
    return buildPwFailureResult(error, args.packageName);
  }
}

export const pwGetTextTool = {
  name: 'pw_getText',
  description: 'Playwright-style getText via injected WebView automation engine.',
  inputSchema: {
    type: 'object' as const,
    properties: {
      selector: { type: 'string', description: 'Playwright-style selector' },
      packageName: { type: 'string', description: 'Optional package name for explicit WebView selection' }
    },
    required: ['selector']
  }
};

export interface PwGetTextArgs {
  selector: string;
  packageName?: string;
}

export async function executePwGetText(args: PwGetTextArgs): Promise<object> {
  try {
    const response = await controller.request('getText', { selector: args.selector, packageName: args.packageName });
    return response;
  } catch (error: unknown) {
    return buildPwFailureResult(error, args.packageName);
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
      timeout: { type: 'number', description: 'Timeout in milliseconds' },
      packageName: { type: 'string', description: 'Optional package name for explicit WebView selection' }
    },
    required: ['selector', 'value']
  }
};

export interface PwSetValueArgs {
  selector: string;
  value: string;
  timeout?: number;
  packageName?: string;
}

export async function executePwSetValue(args: PwSetValueArgs): Promise<object> {
  try {
    const response = await controller.request('setValue', { selector: args.selector, value: args.value, timeout: args.timeout, packageName: args.packageName });
    return response;
  } catch (error: unknown) {
    return buildPwFailureResult(error, args.packageName);
  }
}

export const pwGetReactTreeTool = {
  name: 'pw_getReactTree',
  description: 'Get React component tree via injected WebView automation engine.',
  inputSchema: {
    type: 'object' as const,
    properties: {
      maxDepth: { type: 'number', description: 'Maximum depth to traverse' },
      packageName: { type: 'string', description: 'Optional package name for explicit WebView selection' }
    },
    required: []
  }
};

export interface PwGetReactTreeArgs {
  maxDepth?: number;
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

    const response = await controller.request('getReactTree', { maxDepth: args.maxDepth, packageName: args.packageName });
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

    return buildPwFailureResult(error, args.packageName);
  }
}

export const pwSelectReactComponentTool = {
  name: 'pw_selectReactComponent',
  description: 'Select a React component via injected WebView automation engine.',
  inputSchema: {
    type: 'object' as const,
    properties: {
      query: { type: 'string', description: 'react=ComponentName[prop=value]' },
      packageName: { type: 'string', description: 'Optional package name for explicit WebView selection' }
    },
    required: ['query']
  }
};

export interface PwSelectReactComponentArgs {
  query: string;
  packageName?: string;
}

export async function executePwSelectReactComponent(args: PwSelectReactComponentArgs): Promise<object> {
  try {
    const response = await controller.request('selectReactComponent', { query: args.query, packageName: args.packageName });
    return response;
  } catch (error: unknown) {
    return buildPwFailureResult(error, args.packageName);
  }
}

export const pwWaitForReactUpdateTool = {
  name: 'pw_waitForReactUpdate',
  description: 'Wait for React Fiber update via injected WebView automation engine.',
  inputSchema: {
    type: 'object' as const,
    properties: {
      timeout: { type: 'number', description: 'Timeout in milliseconds' },
      packageName: { type: 'string', description: 'Optional package name for explicit WebView selection' }
    },
    required: []
  }
};

export interface PwWaitForReactUpdateArgs {
  timeout?: number;
  packageName?: string;
}

export async function executePwWaitForReactUpdate(args: PwWaitForReactUpdateArgs): Promise<object> {
  try {
    const response = await controller.request('waitForReactUpdate', { timeout: args.timeout, packageName: args.packageName });
    return response;
  } catch (error: unknown) {
    return buildPwFailureResult(error, args.packageName);
  }
}
