import { PlaywrightController } from '../../playwright/controller.js';

const controller = PlaywrightController.getInstance();

export const pwClickTool = {
  name: 'pw_click',
  description: 'Playwright-style click via injected WebView automation engine.',
  inputSchema: {
    type: 'object' as const,
    properties: {
      selector: { type: 'string', description: 'Playwright-style selector' },
      timeout: { type: 'number', description: 'Timeout in milliseconds' }
    },
    required: ['selector']
  }
};

export interface PwClickArgs {
  selector: string;
  timeout?: number;
}

export async function executePwClick(args: PwClickArgs): Promise<object> {
  const response = await controller.request('click', { selector: args.selector, timeout: args.timeout });
  return response;
}

export const pwFillTool = {
  name: 'pw_fill',
  description: 'Playwright-style fill via injected WebView automation engine.',
  inputSchema: {
    type: 'object' as const,
    properties: {
      selector: { type: 'string', description: 'Playwright-style selector' },
      value: { type: 'string', description: 'Value to fill' },
      timeout: { type: 'number', description: 'Timeout in milliseconds' }
    },
    required: ['selector', 'value']
  }
};

export interface PwFillArgs {
  selector: string;
  value: string;
  timeout?: number;
}

export async function executePwFill(args: PwFillArgs): Promise<object> {
  const response = await controller.request('fill', { selector: args.selector, value: args.value, timeout: args.timeout });
  return response;
}

export const pwPressTool = {
  name: 'pw_press',
  description: 'Playwright-style press via injected WebView automation engine.',
  inputSchema: {
    type: 'object' as const,
    properties: {
      selector: { type: 'string', description: 'Playwright-style selector' },
      key: { type: 'string', description: 'Keyboard key' },
      timeout: { type: 'number', description: 'Timeout in milliseconds' }
    },
    required: ['key']
  }
};

export interface PwPressArgs {
  selector?: string;
  key: string;
  timeout?: number;
}

export async function executePwPress(args: PwPressArgs): Promise<object> {
  const response = await controller.request('press', { selector: args.selector, key: args.key, timeout: args.timeout });
  return response;
}

export const pwWaitForSelectorTool = {
  name: 'pw_waitForSelector',
  description: 'Playwright-style waitForSelector via injected WebView automation engine.',
  inputSchema: {
    type: 'object' as const,
    properties: {
      selector: { type: 'string', description: 'Playwright-style selector' },
      timeout: { type: 'number', description: 'Timeout in milliseconds' },
      state: { type: 'string', description: 'attached or visible' }
    },
    required: ['selector']
  }
};

export interface PwWaitForSelectorArgs {
  selector: string;
  timeout?: number;
  state?: string;
}

export async function executePwWaitForSelector(args: PwWaitForSelectorArgs): Promise<object> {
  const response = await controller.request('waitForSelector', { selector: args.selector, timeout: args.timeout, state: args.state });
  return response;
}

export const pwQuerySelectorTool = {
  name: 'pw_querySelector',
  description: 'Playwright-style querySelector via injected WebView automation engine.',
  inputSchema: {
    type: 'object' as const,
    properties: {
      selector: { type: 'string', description: 'Playwright-style selector' }
    },
    required: ['selector']
  }
};

export interface PwQuerySelectorArgs {
  selector: string;
}

export async function executePwQuerySelector(args: PwQuerySelectorArgs): Promise<object> {
  const response = await controller.request('querySelector', { selector: args.selector });
  return response;
}

export const pwQuerySelectorAllTool = {
  name: 'pw_querySelectorAll',
  description: 'Playwright-style querySelectorAll via injected WebView automation engine.',
  inputSchema: {
    type: 'object' as const,
    properties: {
      selector: { type: 'string', description: 'Playwright-style selector' }
    },
    required: ['selector']
  }
};

export interface PwQuerySelectorAllArgs {
  selector: string;
}

export async function executePwQuerySelectorAll(args: PwQuerySelectorAllArgs): Promise<object> {
  const response = await controller.request('querySelectorAll', { selector: args.selector });
  return response;
}

export const pwEvalTool = {
  name: 'pw_eval',
  description: 'Playwright-style evaluate via injected WebView automation engine.',
  inputSchema: {
    type: 'object' as const,
    properties: {
      expression: { type: 'string', description: 'JavaScript expression to evaluate' }
    },
    required: ['expression']
  }
};

export interface PwEvalArgs {
  expression: string;
}

export async function executePwEval(args: PwEvalArgs): Promise<object> {
  const response = await controller.request('evaluate', { expression: args.expression });
  return response;
}

export const pwGetTextTool = {
  name: 'pw_getText',
  description: 'Playwright-style getText via injected WebView automation engine.',
  inputSchema: {
    type: 'object' as const,
    properties: {
      selector: { type: 'string', description: 'Playwright-style selector' }
    },
    required: ['selector']
  }
};

export interface PwGetTextArgs {
  selector: string;
}

export async function executePwGetText(args: PwGetTextArgs): Promise<object> {
  const response = await controller.request('getText', { selector: args.selector });
  return response;
}

export const pwSetValueTool = {
  name: 'pw_setValue',
  description: 'Playwright-style setValue via injected WebView automation engine.',
  inputSchema: {
    type: 'object' as const,
    properties: {
      selector: { type: 'string', description: 'Playwright-style selector' },
      value: { type: 'string', description: 'Value to set' },
      timeout: { type: 'number', description: 'Timeout in milliseconds' }
    },
    required: ['selector', 'value']
  }
};

export interface PwSetValueArgs {
  selector: string;
  value: string;
  timeout?: number;
}

export async function executePwSetValue(args: PwSetValueArgs): Promise<object> {
  const response = await controller.request('setValue', { selector: args.selector, value: args.value, timeout: args.timeout });
  return response;
}

export const pwGetReactTreeTool = {
  name: 'pw_getReactTree',
  description: 'Get React component tree via injected WebView automation engine.',
  inputSchema: {
    type: 'object' as const,
    properties: {
      maxDepth: { type: 'number', description: 'Maximum depth to traverse' }
    },
    required: []
  }
};

export interface PwGetReactTreeArgs {
  maxDepth?: number;
}

export async function executePwGetReactTree(args: PwGetReactTreeArgs): Promise<object> {
  const response = await controller.request('getReactTree', { maxDepth: args.maxDepth });
  return response;
}

export const pwSelectReactComponentTool = {
  name: 'pw_selectReactComponent',
  description: 'Select a React component via injected WebView automation engine.',
  inputSchema: {
    type: 'object' as const,
    properties: {
      query: { type: 'string', description: 'react=ComponentName[prop=value]' }
    },
    required: ['query']
  }
};

export interface PwSelectReactComponentArgs {
  query: string;
}

export async function executePwSelectReactComponent(args: PwSelectReactComponentArgs): Promise<object> {
  const response = await controller.request('selectReactComponent', { query: args.query });
  return response;
}

export const pwWaitForReactUpdateTool = {
  name: 'pw_waitForReactUpdate',
  description: 'Wait for React Fiber update via injected WebView automation engine.',
  inputSchema: {
    type: 'object' as const,
    properties: {
      timeout: { type: 'number', description: 'Timeout in milliseconds' }
    },
    required: []
  }
};

export interface PwWaitForReactUpdateArgs {
  timeout?: number;
}

export async function executePwWaitForReactUpdate(args: PwWaitForReactUpdateArgs): Promise<object> {
  const response = await controller.request('waitForReactUpdate', { timeout: args.timeout });
  return response;
}
