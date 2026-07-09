/**
 * MCP Tool: ui_getClickableElements
 * Dump the current UI hierarchy and return only clickable/focusable elements.
 */

import { getAdbClient } from '../../adb/adbClient.js';
import { parseUiXml, type UiNode } from '../../ui/xmlParser.js';
import type { McpTool } from '../McpTool.js';

export interface GetClickableElementsArgs {
  /** Also include focusable elements that are not explicitly clickable (default: true). */
  includeFocusable?: boolean;
  /** Filter by package name — only return elements from this package. */
  packageName?: string;
  /** Optional device serial when multiple devices are connected. */
  serial?: string;
}

interface ClickableElement {
  text: string;
  contentDesc: string;
  resourceId: string;
  className: string;
  packageName: string;
  center: { x: number; y: number };
  bounds: { left: number; top: number; right: number; bottom: number };
  clickable: boolean;
  focusable: boolean;
  enabled: boolean;
  checked?: boolean;
  scrollable?: boolean;
}

/**
 * Recursively flattens a UI node tree into a single-level array (depth-first traversal).
 * @param nodes - The root nodes to flatten.
 * @param out - Accumulator array (used internally for recursion).
 * @returns A flat array of all nodes in the tree.
 */
function flattenTree(nodes: UiNode[], out: UiNode[] = []): UiNode[] {
  for (const node of nodes) {
    out.push(node);
    if (node.children?.length) {
      flattenTree(node.children, out);
    }
  }
  return out;
}

/**
 * Implements the `ui_getClickableElements` MCP tool.
 * Dumps the current UI hierarchy and returns only elements that are clickable or focusable,
 * with their text labels, resource IDs, content descriptions, and center tap coordinates.
 */
export class GetClickableElementsTool implements McpTool {
  readonly name = 'ui_getClickableElements';
  readonly description =
    'Dump the current UI hierarchy and return only elements that are clickable or focusable, with their text labels, resource IDs, content descriptions, and center tap coordinates. Use this when you need to quickly find all interactive elements without parsing the full UI tree.';
  readonly inputSchema = {
    type: 'object' as const,
    properties: {
      includeFocusable: {
        type: 'boolean',
        description:
          'Also include focusable elements that are not explicitly clickable (default: true)',
      },
      packageName: {
        type: 'string',
        description: 'Filter by package name — only return elements from this package',
      },
      serial: {
        type: 'string',
        description: 'Device serial number (optional, uses first device if omitted)',
      },
    },
    required: [],
  };

  /**
   * MCP entry point — delegates to {@link executeGetClickableElements}.
   * @param args - Raw arguments from the MCP client (validated against inputSchema).
   * @returns Tool result object with `success` boolean and element list/error.
   */
  async execute(args: Record<string, unknown>): Promise<object> {
    return this.executeGetClickableElements(args as unknown as GetClickableElementsArgs);
  }

  /**
   * Performs the clickable-elements retrieval on the device.
   * Dumps the UI hierarchy via `uiautomator dump`, parses the XML, flattens the tree,
   * and filters for enabled clickable (and optionally focusable) elements.
   * Layout containers (WebView, ViewGroup, FrameLayout) that are focusable but not
   * clickable are excluded to reduce noise.
   * @param args - Typed get-clickable-elements arguments.
   * @returns Element list with count, bounds, and center coordinates, or error.
   */
  async executeGetClickableElements(args: GetClickableElementsArgs): Promise<object> {
    const adb = getAdbClient(args.serial);
    const includeFocusable = args.includeFocusable !== false;

    try {
      // Dump UI hierarchy to device storage and read it back
      const dumpResult = await adb.shell(
        'uiautomator dump --compressed /sdcard/window_dump.xml 2>&1 && echo __DONE__',
      );
      if (!dumpResult.success) {
        return { success: false, error: dumpResult.error || 'Failed to dump UI hierarchy' };
      }

      const catResult = await adb.shell('cat /sdcard/window_dump.xml');
      if (!catResult.success || !catResult.output) {
        return { success: false, error: catResult.error || 'Failed to read UI hierarchy XML' };
      }

      const xml = catResult.output.trim();
      if (!xml?.includes('<hierarchy')) {
        return { success: false, error: 'UI hierarchy XML is empty or malformed' };
      }

      const tree = parseUiXml(xml);
      const allNodes = flattenTree(tree.nodes);

      const elements: ClickableElement[] = allNodes
        .filter((node) => {
          if (!node.enabled) return false;
          if (args.packageName && node.packageName && node.packageName !== args.packageName)
            return false;
          if (node.clickable) return true;
          // Include focusable-only elements, but exclude WebView/ViewGroup containers that are
          // focusable but serve only as layout containers (their content is not in the a11y tree).
          if (includeFocusable && node.focusable) {
            const cls = node.className || '';
            const isContainerOnly =
              cls === 'android.webkit.WebView' ||
              cls === 'android.view.ViewGroup' ||
              cls === 'android.widget.FrameLayout';
            return !isContainerOnly;
          }
          return false;
        })
        .map((node) => {
          const el: ClickableElement = {
            text: node.text || '',
            contentDesc: node.contentDesc || '',
            resourceId: node.resourceId || '',
            className: node.className || '',
            packageName: node.packageName || '',
            center: node.center,
            bounds: node.bounds,
            clickable: node.clickable,
            focusable: node.focusable,
            enabled: node.enabled,
          };
          if (node.checkable) el.checked = node.checked;
          if (node.scrollable) el.scrollable = node.scrollable;
          return el;
        });

      return {
        success: true,
        serial: args.serial,
        count: elements.length,
        elements,
      };
    } catch (error: unknown) {
      const err = error as { message?: string };
      return {
        success: false,
        error: err.message || 'Failed to get clickable elements',
      };
    }
  }
}
