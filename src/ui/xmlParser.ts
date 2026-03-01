/**
 * XML Parser for UIAutomator2 UI Hierarchy
 */

import { XMLParser } from 'fast-xml-parser';

export interface UiNode {
  index: number;
  text: string;
  resourceId: string;
  className: string;
  packageName: string;
  contentDesc: string;
  checkable: boolean;
  checked: boolean;
  clickable: boolean;
  enabled: boolean;
  focusable: boolean;
  focused: boolean;
  scrollable: boolean;
  longClickable: boolean;
  password: boolean;
  selected: boolean;
  visible: boolean;
  bounds: {
    left: number;
    top: number;
    right: number;
    bottom: number;
  };
  center: {
    x: number;
    y: number;
  };
  children: UiNode[];
}

export interface UiTree {
  rotation: number;
  nodes: UiNode[];
}

/**
 * Parse bounds string "[left,top][right,bottom]" to object
 */
function parseBounds(boundsStr: string): { left: number; top: number; right: number; bottom: number } {
  const match = boundsStr.match(/\[(\d+),(\d+)\]\[(\d+),(\d+)\]/);
  if (!match) {
    return { left: 0, top: 0, right: 0, bottom: 0 };
  }
  
  return {
    left: parseInt(match[1], 10),
    top: parseInt(match[2], 10),
    right: parseInt(match[3], 10),
    bottom: parseInt(match[4], 10)
  };
}

/**
 * Calculate center point of bounds
 */
function calculateCenter(bounds: { left: number; top: number; right: number; bottom: number }): { x: number; y: number } {
  return {
    x: Math.round((bounds.left + bounds.right) / 2),
    y: Math.round((bounds.top + bounds.bottom) / 2)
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
    children: []
  };
  
  // Parse children
  const children = xmlNode['node'];
  if (children) {
    if (Array.isArray(children)) {
      node.children = children.map(child => parseNode(child as Record<string, unknown>));
    } else {
      node.children = [parseNode(children as Record<string, unknown>)];
    }
  }
  
  return node;
}

/**
 * Parse UIAutomator2 XML dump to structured tree
 */
export function parseUiXml(xmlContent: string): UiTree {
  const parser = new XMLParser({
    ignoreAttributes: false,
    attributeNamePrefix: '@_',
    allowBooleanAttributes: true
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
  const nodeData = rootNode['node'];
  
  if (nodeData) {
    if (Array.isArray(nodeData)) {
      nodes.push(...nodeData.map(n => parseNode(n as Record<string, unknown>)));
    } else {
      nodes.push(parseNode(nodeData as Record<string, unknown>));
    }
  }
  
  return { rotation, nodes };
}

/**
 * Flatten UI tree to array of nodes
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
 * Find nodes by text (exact match)
 */
export function findByText(nodes: UiNode[], text: string): UiNode[] {
  const flat = flattenUiTree(nodes);
  return flat.filter(node => node.text === text);
}

/**
 * Find nodes by text (contains)
 */
export function findByTextContains(nodes: UiNode[], text: string): UiNode[] {
  const flat = flattenUiTree(nodes);
  return flat.filter(node => node.text.includes(text));
}

/**
 * Find nodes by resource ID
 */
export function findByResourceId(nodes: UiNode[], resourceId: string): UiNode[] {
  const flat = flattenUiTree(nodes);
  return flat.filter(node => node.resourceId === resourceId || node.resourceId.endsWith(`/${resourceId}`));
}

/**
 * Find nodes by class name
 */
export function findByClassName(nodes: UiNode[], className: string): UiNode[] {
  const flat = flattenUiTree(nodes);
  return flat.filter(node => node.className === className || node.className.endsWith(`.${className}`));
}

/**
 * Find nodes by content description
 */
export function findByContentDesc(nodes: UiNode[], contentDesc: string): UiNode[] {
  const flat = flattenUiTree(nodes);
  return flat.filter(node => node.contentDesc === contentDesc);
}

/**
 * Find clickable nodes
 */
export function findClickable(nodes: UiNode[]): UiNode[] {
  const flat = flattenUiTree(nodes);
  return flat.filter(node => node.clickable && node.enabled);
}

/**
 * Convert UiTree to simplified JSON for output
 */
export function treeToJson(tree: UiTree): object {
  return {
    rotation: tree.rotation,
    nodes: tree.nodes
  };
}
