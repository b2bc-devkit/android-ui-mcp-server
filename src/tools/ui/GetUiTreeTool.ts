/**
 * MCP Tool: getUiTree
 * Returns the full UI hierarchy as JSON, with optional filtering.
 */

import { getUiAutomatorBridge } from '../../ui/uiAutomatorBridge.js';
import type { UiNode } from '../../ui/xmlParser.js';
import { treeToJson } from '../../ui/xmlParser.js';
import type { McpTool } from '../McpTool.js';

export interface GetUiTreeArgs {
  /** If true, returns a flat array of all nodes instead of a nested tree structure. */
  flat?: boolean;
  /** Maximum depth of nodes to include (root = 0). Default: unlimited. */
  maxDepth?: number;
  /** Only include nodes whose `packageName` attribute contains this substring. */
  packageFilter?: string;
  /** Only include nodes whose `className` contains this substring. */
  classFilter?: string;
  /** If true, exclude nodes with `displayed=false` or bounds `{0,0,0,0}`. */
  visibleOnly?: boolean;
  /** Include bounds/center in flat mode (default: true). */
  includeBounds?: boolean;
}

/**
 * Checks if a UI node matches the given filter criteria (package, class, visibility).
 * @param node - The UI node to check.
 * @param args - Filter criteria.
 * @returns `true` if the node matches all active filters.
 */
function nodeMatchesFilters(node: UiNode, args: GetUiTreeArgs): boolean {
  if (args.packageFilter && !(node.packageName || '').includes(args.packageFilter)) {
    return false;
  }
  if (args.classFilter && !(node.className || '').includes(args.classFilter)) {
    return false;
  }
  if (args.visibleOnly) {
    const b = node.bounds;
    const isZero = b && b.left === 0 && b.top === 0 && b.right === 0 && b.bottom === 0;
    if (isZero) return false;
  }
  return true;
}

/**
 * Traverses the UI tree depth-first and collects nodes that match the filter criteria,
 * recording each node's depth in the tree.
 * @param nodes - Root nodes to traverse.
 * @param args - Filter criteria (maxDepth, packageFilter, classFilter, visibleOnly).
 * @returns Array of `{ node, depth }` entries for matching nodes.
 */
function flattenWithDepth(
  nodes: UiNode[],
  args: GetUiTreeArgs,
): Array<{ node: UiNode; depth: number }> {
  const result: Array<{ node: UiNode; depth: number }> = [];

  function traverse(nodeList: UiNode[], depth: number): void {
    if (args.maxDepth !== undefined && depth > args.maxDepth) return;
    for (const node of nodeList) {
      if (nodeMatchesFilters(node, args)) {
        result.push({ node, depth });
      }
      if (node.children.length > 0) {
        traverse(node.children, depth + 1);
      }
    }
  }

  traverse(nodes, 0);
  return result;
}

/**
 * Implements the `ui_getTree` MCP tool.
 * Returns the full UI hierarchy as JSON, with optional filtering by depth, package,
 * class, and visibility to reduce response size.
 */
export class GetUiTreeTool implements McpTool {
  readonly name = 'ui_getTree';
  readonly description = `Get the UI hierarchy of the connected Android device as a JSON tree.

Use this to inspect the current screen state and find elements for interaction.

Filtering options reduce response size significantly and are recommended for large screens.
When all filters are default (none applied) and the tree is too large, a summary is returned with a hint to apply filters.`;
  readonly inputSchema = {
    type: 'object' as const,
    properties: {
      flat: {
        type: 'boolean',
        description: 'If true, returns a flat array of all nodes instead of a tree structure',
        default: false,
      },
      maxDepth: {
        type: 'number',
        description: 'Maximum depth of nodes to include (root = 0). Default: unlimited.',
      },
      packageFilter: {
        type: 'string',
        description:
          'Only include nodes whose package attribute matches (substring match). Example: "com.example".',
      },
      classFilter: {
        type: 'string',
        description:
          'Only include nodes whose className matches (substring match). Example: "TextView".',
      },
      visibleOnly: {
        type: 'boolean',
        description:
          'If true, exclude nodes with displayed=false (Android 12+) or bounds {0,0,0,0}.',
      },
      includeBounds: {
        type: 'boolean',
        description: 'Include bounds/center in flat mode (default: true).',
        default: true,
      },
    },
    required: [],
  };

  /**
   * MCP entry point — delegates to {@link executeGetUiTree}.
   * @param args - Raw arguments from the MCP client (validated against inputSchema).
   * @returns Tool result object with `success` boolean and tree/flat nodes/error.
   */
  async execute(args: Record<string, unknown>): Promise<object> {
    return this.executeGetUiTree(args as unknown as GetUiTreeArgs);
  }

  /**
   * Performs the UI tree retrieval on the device.
   * Fetches the full UI hierarchy from UIAutomator2, then either returns a flat array
   * of filtered nodes (when `flat` or any filter is set) or the full nested tree as JSON.
   * Undefined entries are stripped from the output for compactness.
   * @param args - Typed get-ui-tree arguments.
   * @returns UI tree (flat or nested) with node count and rotation, or error.
   */
  async executeGetUiTree(args: GetUiTreeArgs): Promise<object> {
    const bridge = getUiAutomatorBridge();
    const hasFilters = !!(
      args.maxDepth !== undefined ||
      args.packageFilter ||
      args.classFilter ||
      args.visibleOnly
    );

    try {
      bridge.clearCache();
      const tree = await bridge.getUiTree();
      const allWithDepth = flattenWithDepth(tree.nodes, args);

      if (args.flat || hasFilters) {
        const includeBounds = args.includeBounds !== false;

        return {
          success: true,
          rotation: tree.rotation,
          nodeCount: allWithDepth.length,
          filtersApplied: hasFilters
            ? {
                maxDepth: args.maxDepth,
                packageFilter: args.packageFilter,
                classFilter: args.classFilter,
                visibleOnly: args.visibleOnly,
              }
            : undefined,
          nodes: allWithDepth.map(({ node, depth }) => {
            const entry: Record<string, unknown> = {
              text: node.text || undefined,
              resourceId: node.resourceId || undefined,
              className: node.className || undefined,
              contentDesc: node.contentDesc || undefined,
              clickable: node.clickable || undefined,
              enabled: node.enabled || undefined,
              focused: node.focused || undefined,
              scrollable: node.scrollable || undefined,
              depth,
            };
            if (node.checkable) {
              entry.checkable = node.checkable;
              entry.checked = node.checked;
            }
            if (includeBounds) {
              entry.bounds = node.bounds;
              entry.center = node.center;
            }
            // Remove undefined entries for compactness
            return Object.fromEntries(Object.entries(entry).filter(([, v]) => v !== undefined));
          }),
        };
      }

      return {
        success: true,
        ...treeToJson(tree),
      };
    } catch (error: unknown) {
      const err = error as { message?: string };
      return {
        success: false,
        error: err.message || 'Failed to get UI tree',
      };
    }
  }
}
