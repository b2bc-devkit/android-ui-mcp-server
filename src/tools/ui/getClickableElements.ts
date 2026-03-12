import { getAdbClient } from '../../adb/adbClient.js';
import { parseUiXml, UiNode } from '../../ui/xmlParser.js';

export const getClickableElementsTool = {
  name: 'ui_getClickableElements',
  description: 'Dump the current UI hierarchy and return only elements that are clickable or focusable, with their text labels, resource IDs, content descriptions, and center tap coordinates. Use this when you need to quickly find all interactive elements without parsing the full UI tree.',
  inputSchema: {
    type: 'object' as const,
    properties: {
      includeFocusable: {
        type: 'boolean',
        description: 'Also include focusable elements that are not explicitly clickable (default: true)'
      },
      packageName: {
        type: 'string',
        description: 'Filter by package name — only return elements from this package'
      },
      serial: {
        type: 'string',
        description: 'Device serial number (optional, uses first device if omitted)'
      }
    },
    required: []
  }
};

export interface GetClickableElementsArgs {
  includeFocusable?: boolean;
  packageName?: string;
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

function flattenTree(nodes: UiNode[], out: UiNode[] = []): UiNode[] {
  for (const node of nodes) {
    out.push(node);
    if (node.children?.length) {
      flattenTree(node.children, out);
    }
  }
  return out;
}

export async function executeGetClickableElements(args: GetClickableElementsArgs): Promise<object> {
  const adb = getAdbClient(args.serial);
  const includeFocusable = args.includeFocusable !== false;

  try {
    // Dump UI hierarchy to device storage and read it back
    const dumpResult = await adb.shell('uiautomator dump --compressed /sdcard/window_dump.xml 2>&1 && echo __DONE__');
    if (!dumpResult.success) {
      return { success: false, error: dumpResult.error || 'Failed to dump UI hierarchy' };
    }

    const catResult = await adb.shell('cat /sdcard/window_dump.xml');
    if (!catResult.success || !catResult.output) {
      return { success: false, error: catResult.error || 'Failed to read UI hierarchy XML' };
    }

    const xml = catResult.output.trim();
    if (!xml || !xml.includes('<hierarchy')) {
      return { success: false, error: 'UI hierarchy XML is empty or malformed' };
    }

    const tree = parseUiXml(xml);
    const allNodes = flattenTree(tree.nodes);

    const elements: ClickableElement[] = allNodes
      .filter(node => {
        if (!node.enabled) return false;
        if (args.packageName && node.packageName && node.packageName !== args.packageName) return false;
        if (node.clickable) return true;
        // Include focusable-only elements, but exclude WebView/ViewGroup containers that are
        // focusable but serve only as layout containers (their content is not in the a11y tree).
        if (includeFocusable && node.focusable) {
          const cls = node.className || '';
          const isContainerOnly = cls === 'android.webkit.WebView' || cls === 'android.view.ViewGroup' || cls === 'android.widget.FrameLayout';
          return !isContainerOnly;
        }
        return false;
      })
      .map(node => {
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
      elements
    };
  } catch (error: unknown) {
    const err = error as { message?: string };
    return {
      success: false,
      error: err.message || 'Failed to get clickable elements'
    };
  }
}
