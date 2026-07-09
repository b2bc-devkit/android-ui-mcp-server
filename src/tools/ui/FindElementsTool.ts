/**
 * MCP Tool: ui_findElements
 * Find elements by XPath, class name, text, resource ID, content description, or package name.
 * Supports webview mode for DOM element search via CSS selector.
 */

import { SelectorBuilder } from '../../ui/selectorEngine.js';
import { getUiAutomatorBridge } from '../../ui/uiAutomatorBridge.js';
import { flattenUiTree } from '../../ui/xmlParser.js';
import { getChromeDevToolsBridge } from '../../webview/chromeDevTools.js';
import type { McpTool } from '../McpTool.js';

export interface FindElementsArgs {
  /** Raw XPath expression against UIAutomator XML (elements are `<node>` tags). */
  xpath?: string;
  /** Android class name to match, e.g. `android.widget.Button`. */
  className?: string;
  /** Exact text match against the element's `text` attribute. */
  text?: string;
  /** Partial (substring) text match (case-sensitive). */
  textContains?: string;
  /** Resource ID to match, e.g. `com.example:id/button`. */
  resourceId?: string;
  /** Content description / accessibility label to match. */
  contentDesc?: string;
  /** Filter elements by app package name, e.g. `com.example.app`. */
  packageName?: string;
  /** If true, only return elements marked as `clickable`. */
  clickableOnly?: boolean;
  /** How text/contentDesc/resourceId values are matched: `exact`, `contains` (default), or `regex`. */
  matchMode?: 'exact' | 'contains' | 'regex';
  /** Maximum number of elements to return (default: 50). */
  limit?: number;
  /** If true, search in the connected WebView DOM instead of native UI. */
  webview?: boolean;
  /** CSS selector for WebView mode (used when `webview: true`). */
  css?: string;
  /** Optional device serial when multiple devices are connected (native UI mode only). */
  serial?: string;
}

/**
 * Implements the `ui_findElements` MCP tool.
 * Finds UI elements by XPath, class name, text, resource ID, content description, or package name.
 * Supports a WebView mode for DOM element search via CSS selectors.
 */
export class FindElementsTool implements McpTool {
  readonly name = 'ui_findElements';
  readonly description =
    `Find all UI elements matching given criteria. Supports multiple selector types:
- xpath: Raw XPath expression against UIAutomator XML (elements are <node> with attributes)
- className: Android class name, e.g. "android.widget.Button"
- text: Exact text match
- textContains: Partial text match (case-sensitive substring)
- resourceId: Resource ID, e.g. "com.example:id/button"
- contentDesc: Content description (accessibility label)
- packageName: Filter by app package, e.g. "com.example.app"

Multiple criteria are ANDed together (all must match).

XPath note: UIAutomator elements use <node> tags, so use //node[@class='android.widget.Button'] not //android.widget.Button.`;
  readonly inputSchema = {
    type: 'object' as const,
    properties: {
      xpath: {
        type: 'string',
        description: 'Raw XPath expression. Elements are <node> tags so use //node[@class="..."]',
      },
      className: {
        type: 'string',
        description: 'Android class name, e.g. "android.widget.Button", "android.webkit.WebView"',
      },
      text: {
        type: 'string',
        description: 'Exact text match',
      },
      textContains: {
        type: 'string',
        description: 'Partial text match (substring)',
      },
      resourceId: {
        type: 'string',
        description: 'Resource ID, e.g. "com.example:id/submit"',
      },
      contentDesc: {
        type: 'string',
        description: 'Content description / accessibility label',
      },
      packageName: {
        type: 'string',
        description: 'Package name filter, e.g. "com.example.app"',
      },
      clickableOnly: {
        type: 'boolean',
        description: 'Only return clickable elements (default: false)',
      },
      matchMode: {
        type: 'string',
        enum: ['exact', 'contains', 'regex'],
        description:
          'How text/contentDesc/resourceId values are matched. "exact": full string equality, "contains": substring (default), "regex": JavaScript RegExp applied to text, contentDesc, and resourceId.',
      },
      limit: {
        type: 'number',
        description: 'Maximum number of elements to return (default: 50)',
      },
      webview: {
        type: 'boolean',
        description:
          'Search in connected WebView DOM instead of native UI (requires an active WebView connection)',
      },
      css: {
        type: 'string',
        description: 'CSS selector for WebView mode (used when webview: true)',
      },
      serial: {
        type: 'string',
        description:
          'Optional device serial when multiple devices are connected (native UI mode only)',
      },
    },
    required: [],
  };

  /**
   * MCP entry point — delegates to {@link executeFindElements}.
   * @param args - Raw arguments from the MCP client (validated against inputSchema).
   * @returns Tool result object with `success` boolean and element list/error.
   */
  async execute(args: Record<string, unknown>): Promise<object> {
    return this.executeFindElements(args as unknown as FindElementsArgs);
  }

  /**
   * Performs the element search on the device.
   * In WebView mode, queries the DOM via CSS selector and returns node bounds.
   * In native mode, builds an XPath from named criteria (or uses a raw XPath),
   * queries UIAutomator2, and applies post-filters for `textContains` and `regex` modes.
   * Multiple criteria are ANDed together.
   * @param args - Typed find-elements arguments.
   * @returns Element list with count, bounds, and metadata, or error with suggestions.
   */
  // biome-ignore lint/complexity/noExcessiveCognitiveComplexity: element finder with webview/native modes, multi-criteria filtering, and bounds extraction
  async executeFindElements(args: FindElementsArgs): Promise<object> {
    // WebView DOM mode
    if (args.webview) {
      const bridge = getChromeDevToolsBridge();
      if (!bridge.isConnected()) {
        return {
          success: false,
          error: 'Not connected to any WebView',
          errorCode: 'NOT_CONNECTED',
          hint: 'Connect first via ui_webview connect or any pw_* tool, then retry with webview: true',
        };
      }

      const selector = args.css || args.text || args.xpath;
      if (!selector) {
        return {
          success: false,
          error: 'css selector is required in webview mode',
          errorCode: 'MISSING_SELECTOR',
          suggestion: 'Pass css: "button.submit" or xpath: "//button" with webview: true',
        };
      }

      try {
        const nodeIds = await bridge.querySelectorAll(selector);
        if (nodeIds.length === 0) {
          return { success: true, count: 0, returned: 0, elements: [], mode: 'webview' };
        }

        const limit = args.limit ?? 50;
        const limited = nodeIds.slice(0, limit);

        const elements = await Promise.all(
          limited.map(async (nodeId, index) => {
            const bounds = await bridge.getNodeBounds(nodeId).catch(() => null);
            return {
              index,
              nodeId,
              bounds: bounds
                ? {
                    left: bounds.x,
                    top: bounds.y,
                    right: bounds.x + bounds.width,
                    bottom: bounds.y + bounds.height,
                  }
                : null,
              center: bounds
                ? {
                    x: Math.round(bounds.x + bounds.width / 2),
                    y: Math.round(bounds.y + bounds.height / 2),
                  }
                : null,
            };
          }),
        );

        return {
          success: true,
          count: nodeIds.length,
          returned: elements.length,
          elements,
          mode: 'webview',
          packageName: bridge.getConnectedPackageName(),
        };
      } catch (error) {
        return {
          success: false,
          // biome-ignore lint/nursery/noBaseToString: String() on unknown error is intentional
          error: error instanceof Error ? error.message : String(error),
          errorCode: 'WEBVIEW_ERROR',
          mode: 'webview',
        };
      }
    }

    const bridge = getUiAutomatorBridge();

    const hasAnySelector =
      args.xpath ||
      args.className ||
      args.text ||
      args.textContains ||
      args.resourceId ||
      args.contentDesc ||
      args.packageName ||
      args.clickableOnly;

    if (!hasAnySelector) {
      return {
        success: false,
        error:
          'At least one selector criterion is required (xpath, className, text, textContains, resourceId, contentDesc, packageName, or clickableOnly)',
        errorCode: 'MISSING_SELECTOR',
        suggestion:
          'Provide at least one search criterion. Example: { className: "android.widget.Button" } or { clickableOnly: true }',
      };
    }

    try {
      bridge.clearCache();

      if (args.xpath) {
        // Direct XPath mode
        const elements = await bridge.findByXPath(args.xpath);
        const limit = args.limit ?? 50;
        const limited = elements.slice(0, limit);
        return {
          success: true,
          count: elements.length,
          returned: limited.length,
          elements: limited.map((el, index) => ({
            index,
            text: el.node.text,
            resourceId: el.node.resourceId,
            className: el.node.className,
            contentDesc: el.node.contentDesc,
            bounds: el.node.bounds,
            center: el.node.center,
            clickable: el.node.clickable,
            enabled: el.node.enabled,
            packageName: el.node.packageName,
          })),
        };
      }

      const matchMode = args.matchMode ?? 'contains';

      // Build XPath from named conditions
      // For regex mode, skip XPath text/resourceId/contentDesc filters and do them as post-filter
      const builder = new SelectorBuilder();
      if (args.className) builder.byClass(args.className);
      if (args.text && matchMode === 'exact') builder.byText(args.text);
      if (args.text && matchMode === 'contains') builder.byTextContains(args.text);
      if (args.resourceId && matchMode === 'exact') builder.byResourceId(args.resourceId);
      if (args.resourceId && matchMode === 'contains')
        builder.byResourceIdContains(args.resourceId);
      if (args.contentDesc && matchMode === 'exact') builder.byContentDesc(args.contentDesc);
      if (args.contentDesc && matchMode === 'contains')
        builder.byContentDescContains(args.contentDesc);
      if (args.packageName) builder.byPackage(args.packageName);
      if (args.clickableOnly) builder.clickable();

      const xpath = builder.build();
      let elements = await bridge.findByXPath(xpath);

      // textContains requires post-filter
      if (args.textContains) {
        const needle = args.textContains;
        elements = elements.filter((el) => el.node.text?.includes(needle));
      }

      // Regex post-filter
      if (matchMode === 'regex') {
        const buildRegex = (pattern: string): RegExp => new RegExp(pattern, 'i');
        if (args.text) {
          const re = buildRegex(args.text);
          elements = elements.filter(
            (el) => re.test(el.node.text || '') || re.test(el.node.contentDesc || ''),
          );
        }
        if (args.resourceId) {
          const re = buildRegex(args.resourceId);
          elements = elements.filter((el) => re.test(el.node.resourceId || ''));
        }
        if (args.contentDesc && !args.text) {
          const re = buildRegex(args.contentDesc);
          elements = elements.filter((el) => re.test(el.node.contentDesc || ''));
        }
      }

      if (elements.length === 0) {
        const tree = await bridge.getUiTree();
        const all = flattenUiTree(tree.nodes);
        const sample = all
          .filter((n) => n.className)
          .map((n) => n.className)
          .filter((v, i, a) => a.indexOf(v) === i)
          .slice(0, 10);

        return {
          success: true,
          count: 0,
          returned: 0,
          elements: [],
          suggestion:
            'No elements found. Check criteria or use ui_getUiTree to explore the screen.',
          availableClasses: sample,
        };
      }

      const limit = args.limit ?? 50;
      const limited = elements.slice(0, limit);
      return {
        success: true,
        count: elements.length,
        returned: limited.length,
        elements: limited.map((el, index) => {
          const entry: Record<string, unknown> = {
            index,
            text: el.node.text,
            resourceId: el.node.resourceId,
            className: el.node.className,
            contentDesc: el.node.contentDesc,
            bounds: el.node.bounds,
            center: el.node.center,
            clickable: el.node.clickable,
            enabled: el.node.enabled,
            packageName: el.node.packageName,
          };
          if (el.node.checkable) {
            entry.checkable = el.node.checkable;
            entry.checked = el.node.checked;
          }
          return entry;
        }),
      };
    } catch (error: unknown) {
      const err = error as { message?: string };
      return {
        success: false,
        error: err.message || 'Find elements failed',
        errorCode: 'FIND_ERROR',
      };
    }
  }
}
