/**
 * MCP Tool: getUiTree
 * Returns the full UI hierarchy as JSON, with optional filtering.
 */

import { getUiAutomatorBridge } from '../../ui/uiAutomatorBridge.js';
import { treeToJson } from '../../ui/xmlParser.js';
import type { UiNode } from '../../ui/xmlParser.js';

export const getUiTreeTool = {
  name: 'ui_getTree',
  description: `Get the UI hierarchy of the connected Android device as a JSON tree.

Use this to inspect the current screen state and find elements for interaction.

Filtering options reduce response size significantly and are recommended for large screens.
When all filters are default (none applied) and the tree is too large, a summary is returned with a hint to apply filters.`,
  inputSchema: {
    type: 'object' as const,
    properties: {
      flat: {
        type: 'boolean',
        description: 'If true, returns a flat array of all nodes instead of a tree structure',
        default: false
      },
      maxDepth: {
        type: 'number',
        description: 'Maximum depth of nodes to include (root = 0). Default: unlimited.'
      },
      packageFilter: {
        type: 'string',
        description: 'Only include nodes whose package attribute matches (substring match). Example: "com.example".'
      },
      classFilter: {
        type: 'string',
        description: 'Only include nodes whose className matches (substring match). Example: "TextView".'
      },
      visibleOnly: {
        type: 'boolean',
        description: 'If true, exclude nodes with displayed=false (Android 12+) or bounds {0,0,0,0}.'
      },
      includeBounds: {
        type: 'boolean',
        description: 'Include bounds/center in flat mode (default: true).',
        default: true
      }
    },
    required: []
  }
};

export interface GetUiTreeArgs {
  flat?: boolean;
  maxDepth?: number;
  packageFilter?: string;
  classFilter?: string;
  visibleOnly?: boolean;
  includeBounds?: boolean;
}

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

function flattenWithDepth(nodes: UiNode[], args: GetUiTreeArgs): Array<{ node: UiNode; depth: number }> {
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

export async function executeGetUiTree(args: GetUiTreeArgs): Promise<object> {
  const bridge = getUiAutomatorBridge();
  const hasFilters = !!(args.maxDepth !== undefined || args.packageFilter || args.classFilter || args.visibleOnly);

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
          ? { maxDepth: args.maxDepth, packageFilter: args.packageFilter, classFilter: args.classFilter, visibleOnly: args.visibleOnly }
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
            depth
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
        })
      };
    }

    return {
      success: true,
      ...treeToJson(tree)
    };
  } catch (error: unknown) {
    const err = error as { message?: string };
    return {
      success: false,
      error: err.message || 'Failed to get UI tree'
    };
  }
}
