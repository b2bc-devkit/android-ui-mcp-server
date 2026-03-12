/**
 * MCP Tools: pw_scroll, pw_scrollTo, pw_scrollIntoView
 * JavaScript-based scrolling inside WebView content.
 */

import { PlaywrightController, isPlaywrightBootstrapError } from '../../playwright/controller.js';

const controller = PlaywrightController.getInstance();

// --- pw_scroll ---

export const pwScrollTool = {
  name: 'pw_scroll',
  description: `Scroll an element (or the page) by a relative delta using element.scrollBy().

Unlike ui_swipe which uses ADB native touch gestures, this tool uses JavaScript scrollBy()
and works even when CSS touch-action or pointer-events block native swipe gestures from
reaching the WebView content.

If no selector is provided, scrolls the document scrolling element (page-level scroll).

Examples:
- Scroll down 300px: pw_scroll with deltaY: 300
- Scroll up 200px: pw_scroll with deltaY: -200
- Scroll element: pw_scroll with selector: ".scroll-container", deltaY: 500`,
  inputSchema: {
    type: 'object' as const,
    properties: {
      selector: { type: 'string', description: 'CSS/Playwright selector of the scrollable element (optional — defaults to page)' },
      deltaX: { type: 'number', description: 'Horizontal scroll delta in pixels (positive = right, default: 0)' },
      deltaY: { type: 'number', description: 'Vertical scroll delta in pixels (positive = down, default: 0)' },
      timeoutMs: { type: 'number', description: 'CDP RPC timeout in milliseconds (default: 30000)' },
      packageName: { type: 'string', description: 'Optional package name for explicit WebView selection' }
    },
    required: []
  }
};

export interface PwScrollArgs {
  selector?: string;
  deltaX?: number;
  deltaY?: number;
  timeoutMs?: number;
  packageName?: string;
}

export async function executePwScroll(args: PwScrollArgs): Promise<object> {
  try {
    const response = await controller.request('scroll', {
      selector: args.selector,
      deltaX: args.deltaX,
      deltaY: args.deltaY,
      packageName: args.packageName
    }, args.timeoutMs);
    return response;
  } catch (error: unknown) {
    return buildScrollFailureResult(error, args.packageName);
  }
}

// --- pw_scrollTo ---

export const pwScrollToTool = {
  name: 'pw_scrollTo',
  description: `Scroll an element (or the page) to an absolute position using element.scrollTo().

Sets the scroll position to exact x/y coordinates. If no selector is provided,
scrolls the document scrolling element.

Example: pw_scrollTo with x: 0, y: 0 scrolls back to top.`,
  inputSchema: {
    type: 'object' as const,
    properties: {
      selector: { type: 'string', description: 'CSS/Playwright selector of the scrollable element (optional — defaults to page)' },
      x: { type: 'number', description: 'Absolute horizontal scroll position in pixels' },
      y: { type: 'number', description: 'Absolute vertical scroll position in pixels' },
      timeoutMs: { type: 'number', description: 'CDP RPC timeout in milliseconds (default: 30000)' },
      packageName: { type: 'string', description: 'Optional package name for explicit WebView selection' }
    },
    required: []
  }
};

export interface PwScrollToArgs {
  selector?: string;
  x?: number;
  y?: number;
  timeoutMs?: number;
  packageName?: string;
}

export async function executePwScrollTo(args: PwScrollToArgs): Promise<object> {
  try {
    const response = await controller.request('scrollTo', {
      selector: args.selector,
      x: args.x,
      y: args.y,
      packageName: args.packageName
    }, args.timeoutMs);
    return response;
  } catch (error: unknown) {
    return buildScrollFailureResult(error, args.packageName);
  }
}

// --- pw_scrollIntoView ---

export const pwScrollIntoViewTool = {
  name: 'pw_scrollIntoView',
  description: `Scroll an element into the visible viewport using element.scrollIntoView().

The element is scrolled to the center of the viewport with smooth behavior.
Useful for bringing off-screen elements into view before interacting with them.`,
  inputSchema: {
    type: 'object' as const,
    properties: {
      selector: { type: 'string', description: 'CSS/Playwright selector of the element to scroll into view' },
      timeoutMs: { type: 'number', description: 'CDP RPC timeout in milliseconds (default: 30000)' },
      packageName: { type: 'string', description: 'Optional package name for explicit WebView selection' }
    },
    required: ['selector']
  }
};

export interface PwScrollIntoViewArgs {
  selector: string;
  timeoutMs?: number;
  packageName?: string;
}

export async function executePwScrollIntoView(args: PwScrollIntoViewArgs): Promise<object> {
  try {
    const response = await controller.request('scrollIntoView', {
      selector: args.selector,
      packageName: args.packageName
    }, args.timeoutMs);
    return response;
  } catch (error: unknown) {
    return buildScrollFailureResult(error, args.packageName);
  }
}

// --- shared error helper ---

function buildScrollFailureResult(error: unknown, packageName?: string): object {
  const result: Record<string, unknown> = {
    success: false,
    error: error instanceof Error ? error.message : String(error)
  };

  if (isPlaywrightBootstrapError(error)) {
    result.code = error.code;
    result.hint = 'Ensure a WebView with content is visible and connected first.';
    if (error.availablePackages.length > 0) {
      result.availablePackages = error.availablePackages;
    }
  }

  if (packageName) result.packageName = packageName;
  return result;
}
