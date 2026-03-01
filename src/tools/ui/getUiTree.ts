/**
 * MCP Tool: getUiTree
 * Returns the full UI hierarchy as JSON
 */

import { getUiAutomatorBridge } from '../../ui/uiAutomatorBridge.js';
import { treeToJson } from '../../ui/xmlParser.js';

export const getUiTreeTool = {
  name: 'ui_getTree',
  description: 'Get the full UI hierarchy of the connected Android device as a JSON tree. Use this to inspect the current screen state and find elements for interaction.',
  inputSchema: {
    type: 'object' as const,
    properties: {
      flat: {
        type: 'boolean',
        description: 'If true, returns a flat array of all nodes instead of a tree structure',
        default: false
      }
    },
    required: []
  }
};

export interface GetUiTreeArgs {
  flat?: boolean;
}

export async function executeGetUiTree(args: GetUiTreeArgs): Promise<object> {
  const bridge = getUiAutomatorBridge();
  
  try {
    // Clear cache to get fresh state
    bridge.clearCache();
    
    const tree = await bridge.getUiTree();
    
    if (args.flat) {
      // Import flattenUiTree for flat view
      const { flattenUiTree } = await import('../../ui/xmlParser.js');
      const flatNodes = flattenUiTree(tree.nodes);
      
      return {
        success: true,
        rotation: tree.rotation,
        nodeCount: flatNodes.length,
        nodes: flatNodes.map(node => ({
          text: node.text,
          resourceId: node.resourceId,
          className: node.className,
          contentDesc: node.contentDesc,
          bounds: node.bounds,
          center: node.center,
          clickable: node.clickable,
          enabled: node.enabled,
          focusable: node.focusable,
          focused: node.focused,
          scrollable: node.scrollable
        }))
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
