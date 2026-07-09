/**
 * XML Parser for UIAutomator2 UI Hierarchy
 */

import { XMLParser } from 'fast-xml-parser';

const BOUNDS_RE = /\[(\d+),(\d+)\]\[(\d+),(\d+)\]/;

/**
 * Represents a single node in the parsed UI hierarchy tree.
 * Mirrors the attributes of a `<node>` element from `uiautomator dump`.
 */
export interface UiNode {
  /** Zero-based position among siblings. */
  index: number;
  /** Visible text content of the element. */
  text: string;
  /** Android resource identifier (e.g. `com.example:id/button`). */
  resourceId: string;
  /** Fully-qualified Android widget class name. */
  className: string;
  /** Package name of the running application. */
  packageName: string;
  /** Accessibility content description. */
  contentDesc: string;
  /** Whether the element is checkable. */
  checkable: boolean;
  /** Whether the element is currently checked. */
  checked: boolean;
  /** Whether the element responds to click events. */
  clickable: boolean;
  /** Whether the element is enabled. */
  enabled: boolean;
  /** Whether the element can receive focus. */
  focusable: boolean;
  /** Whether the element currently has focus. */
  focused: boolean;
  /** Whether the element is scrollable. */
  scrollable: boolean;
  /** Whether the element supports long-click. */
  longClickable: boolean;
  /** Whether the element masks input (password field). */
  password: boolean;
  /** Whether the element is currently selected. */
  selected: boolean;
  /** Whether the element has a non-zero visible bounds. */
  visible: boolean;
  /** Bounding rectangle in screen pixels. */
  bounds: {
    left: number;
    top: number;
    right: number;
    bottom: number;
  };
  /** Pre-calculated center point of the bounding rectangle. */
  center: {
    x: number;
    y: number;
  };
  /** Child nodes in document order. */
  children: UiNode[];
}

/**
 * The root of a parsed UI hierarchy: screen rotation plus top-level nodes.
 */
export interface UiTree {
  /** Screen rotation in degrees (0, 90, 180, 270). */
  rotation: number;
  /** Top-level node(s) from the `<hierarchy>` element. */
  nodes: UiNode[];
}

/**
 * Parse bounds string "[left,top][right,bottom]" to object
 */
function parseBounds(boundsStr: string): {
  left: number;
  top: number;
  right: number;
  bottom: number;
} {
  const match = boundsStr.match(BOUNDS_RE);
  if (!match) {
    return { left: 0, top: 0, right: 0, bottom: 0 };
  }

  return {
    left: parseInt(match[1], 10),
    top: parseInt(match[2], 10),
    right: parseInt(match[3], 10),
    bottom: parseInt(match[4], 10),
  };
}

/**
 * Calculate center point of bounds
 */
function calculateCenter(bounds: { left: number; top: number; right: number; bottom: number }): {
  x: number;
  y: number;
} {
  return {
    x: Math.round((bounds.left + bounds.right) / 2),
    y: Math.round((bounds.top + bounds.bottom) / 2),
  };
}

/**
 * Parse boolean attribute
 */
function parseBoolean(value: string | undefined): boolean {
  return value === 'true';
}

/**
 * Convert XML node to UiNode
 */
function parseNode(xmlNode: Record<string, unknown>): UiNode {
  const attrs = xmlNode as Record<string, string | undefined>;
  const bounds = parseBounds(attrs['@_bounds'] || '[0,0][0,0]');

  const node: UiNode = {
    index: parseInt(attrs['@_index'] || '0', 10),
    text: attrs['@_text'] || '',
    resourceId: attrs['@_resource-id'] || '',
    className: attrs['@_class'] || '',
    packageName: attrs['@_package'] || '',
    contentDesc: attrs['@_content-desc'] || '',
    checkable: parseBoolean(attrs['@_checkable']),
    checked: parseBoolean(attrs['@_checked']),
    clickable: parseBoolean(attrs['@_clickable']),
    enabled: parseBoolean(attrs['@_enabled']),
    focusable: parseBoolean(attrs['@_focusable']),
    focused: parseBoolean(attrs['@_focused']),
    scrollable: parseBoolean(attrs['@_scrollable']),
    longClickable: parseBoolean(attrs['@_long-clickable']),
    password: parseBoolean(attrs['@_password']),
    selected: parseBoolean(attrs['@_selected']),
    visible: bounds.right > bounds.left && bounds.bottom > bounds.top,
    bounds,
    center: calculateCenter(bounds),
    children: [],
  };

  // Parse children
  const children = xmlNode.node;
  if (children) {
    if (Array.isArray(children)) {
      node.children = children.map((child) => parseNode(child as Record<string, unknown>));
    } else {
      node.children = [parseNode(children as Record<string, unknown>)];
    }
  }

  return node;
}

/**
 * Parses a UIAutomator2 XML dump into a structured {@link UiTree}.
 * @param xmlContent - Raw XML string from `uiautomator dump`.
 * @returns Parsed tree with rotation and top-level nodes.
 */
export function parseUiXml(xmlContent: string): UiTree {
  const parser = new XMLParser({
    ignoreAttributes: false,
    attributeNamePrefix: '@_',
    allowBooleanAttributes: true,
  });

  const parsed = parser.parse(xmlContent);

  // Handle different root element scenarios
  let rootNode: Record<string, unknown> | null = null;
  let rotation = 0;

  if (parsed.hierarchy) {
    rootNode = parsed.hierarchy;
    rotation = parseInt(parsed.hierarchy['@_rotation'] || '0', 10);
  } else if (parsed.node) {
    rootNode = { node: parsed.node };
  }

  if (!rootNode) {
    return { rotation: 0, nodes: [] };
  }

  // Parse nodes
  const nodes: UiNode[] = [];
  const nodeData = rootNode.node;

  if (nodeData) {
    if (Array.isArray(nodeData)) {
      nodes.push(...nodeData.map((n) => parseNode(n as Record<string, unknown>)));
    } else {
      nodes.push(parseNode(nodeData as Record<string, unknown>));
    }
  }

  return { rotation, nodes };
}

/**
 * Flattens a nested UI tree into a flat array of all nodes (depth-first).
 * @param nodes - The top-level nodes to traverse.
 * @returns Flat array containing every node in the tree.
 */
export function flattenUiTree(nodes: UiNode[]): UiNode[] {
  const result: UiNode[] = [];

  function traverse(nodeList: UiNode[]) {
    for (const node of nodeList) {
      result.push(node);
      if (node.children.length > 0) {
        traverse(node.children);
      }
    }
  }

  traverse(nodes);
  return result;
}

/**
 * Finds all nodes whose `text` attribute exactly matches the given string.
 * @param nodes - The top-level nodes to search.
 * @param text - The exact text to match.
 * @returns Matching nodes.
 */
export function findByText(nodes: UiNode[], text: string): UiNode[] {
  const flat = flattenUiTree(nodes);
  return flat.filter((node) => node.text === text);
}

/**
 * Finds all nodes whose `text` attribute contains the given substring.
 * @param nodes - The top-level nodes to search.
 * @param text - The substring to search for.
 * @returns Matching nodes.
 */
export function findByTextContains(nodes: UiNode[], text: string): UiNode[] {
  const flat = flattenUiTree(nodes);
  return flat.filter((node) => node.text.includes(text));
}

/**
 * Finds all nodes whose `resourceId` matches (exact or suffix match after `/`).
 * @param nodes - The top-level nodes to search.
 * @param resourceId - The resource id to match (full or short form).
 * @returns Matching nodes.
 */
export function findByResourceId(nodes: UiNode[], resourceId: string): UiNode[] {
  const flat = flattenUiTree(nodes);
  return flat.filter(
    (node) => node.resourceId === resourceId || node.resourceId.endsWith(`/${resourceId}`),
  );
}

/**
 * Finds all nodes whose `className` matches (exact or suffix match after `.`).
 * @param nodes - The top-level nodes to search.
 * @param className - The class name to match (full or simple form).
 * @returns Matching nodes.
 */
export function findByClassName(nodes: UiNode[], className: string): UiNode[] {
  const flat = flattenUiTree(nodes);
  return flat.filter(
    (node) => node.className === className || node.className.endsWith(`.${className}`),
  );
}

/**
 * Finds all nodes whose `contentDesc` exactly matches the given string.
 * @param nodes - The top-level nodes to search.
 * @param contentDesc - The content description to match.
 * @returns Matching nodes.
 */
export function findByContentDesc(nodes: UiNode[], contentDesc: string): UiNode[] {
  const flat = flattenUiTree(nodes);
  return flat.filter((node) => node.contentDesc === contentDesc);
}

/**
 * Finds all nodes that are both clickable and enabled.
 * @param nodes - The top-level nodes to search.
 * @returns Matching nodes.
 */
export function findClickable(nodes: UiNode[]): UiNode[] {
  const flat = flattenUiTree(nodes);
  return flat.filter((node) => node.clickable && node.enabled);
}

/**
 * Converts a {@link UiTree} to a plain JSON-serializable object.
 * @param tree - The parsed UI tree.
 * @returns An object with `rotation` and `nodes` properties.
 */
export function treeToJson(tree: UiTree): object {
  return {
    rotation: tree.rotation,
    nodes: tree.nodes,
  };
}
