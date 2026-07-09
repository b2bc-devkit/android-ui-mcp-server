import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { UiNode, UiTree } from '../../../src/ui/xmlParser.js';

const getUiTree = vi.fn();
const clearCache = vi.fn();

vi.mock('../../../src/ui/uiAutomatorBridge.js', () => ({
  getUiAutomatorBridge: vi.fn(() => ({ getUiTree, clearCache })),
}));

const { GetUiTreeTool } = await import('../../../src/tools/ui/GetUiTreeTool.js');
const executeGetUiTree = (args: Record<string, unknown>) => new GetUiTreeTool().execute(args);

function makeNode(overrides: Partial<UiNode>): UiNode {
  return {
    index: 0,
    text: '',
    resourceId: '',
    className: '',
    packageName: 'com.example.app',
    contentDesc: '',
    checkable: false,
    checked: false,
    clickable: false,
    enabled: true,
    focusable: false,
    focused: false,
    scrollable: false,
    longClickable: false,
    password: false,
    selected: false,
    visible: true,
    bounds: { left: 0, top: 0, right: 100, bottom: 100 },
    center: { x: 50, y: 50 },
    children: [],
    ...overrides,
  };
}

describe('executeGetUiTree', () => {
  beforeEach(() => {
    getUiTree.mockReset();
    clearCache.mockReset();
  });

  it('returns the raw tree structure when no filters/flat are requested', async () => {
    const tree: UiTree = { rotation: 0, nodes: [makeNode({ text: 'Root' })] };
    getUiTree.mockResolvedValue(tree);

    const result = (await executeGetUiTree({})) as {
      success: boolean;
      rotation: number;
      nodes: UiNode[];
    };

    expect(clearCache).toHaveBeenCalled();
    expect(result.success).toBe(true);
    expect(result.rotation).toBe(0);
    expect(result.nodes).toHaveLength(1);
  });

  it('flattens nodes and annotates depth when flat=true', async () => {
    const child = makeNode({ text: 'Child', className: 'android.widget.TextView' });
    const root = makeNode({
      text: 'Root',
      className: 'android.widget.FrameLayout',
      children: [child],
    });
    getUiTree.mockResolvedValue({ rotation: 0, nodes: [root] });

    const result = (await executeGetUiTree({ flat: true })) as {
      success: boolean;
      nodeCount: number;
      nodes: Array<{ text?: string; depth: number }>;
    };

    expect(result.success).toBe(true);
    expect(result.nodeCount).toBe(2);
    expect(result.nodes[0]).toMatchObject({ text: 'Root', depth: 0 });
    expect(result.nodes[1]).toMatchObject({ text: 'Child', depth: 1 });
  });

  it('applies packageFilter and classFilter substring matching', async () => {
    const matching = makeNode({
      text: 'Match',
      packageName: 'com.example.app',
      className: 'android.widget.Button',
    });
    const nonMatching = makeNode({
      text: 'Skip',
      packageName: 'com.other.app',
      className: 'android.widget.TextView',
    });
    getUiTree.mockResolvedValue({ rotation: 0, nodes: [matching, nonMatching] });

    const result = (await executeGetUiTree({
      packageFilter: 'com.example',
      classFilter: 'Button',
    })) as {
      nodeCount: number;
      nodes: Array<{ text?: string }>;
    };

    expect(result.nodeCount).toBe(1);
    expect(result.nodes[0].text).toBe('Match');
  });

  it('respects maxDepth by excluding deeper nodes', async () => {
    const grandchild = makeNode({ text: 'Grandchild' });
    const child = makeNode({ text: 'Child', children: [grandchild] });
    const root = makeNode({ text: 'Root', children: [child] });
    getUiTree.mockResolvedValue({ rotation: 0, nodes: [root] });

    const result = (await executeGetUiTree({ maxDepth: 1 })) as { nodeCount: number };
    // depth 0 (root) + depth 1 (child) included, depth 2 (grandchild) excluded
    expect(result.nodeCount).toBe(2);
  });

  it('excludes zero-bounds nodes when visibleOnly=true', async () => {
    const hidden = makeNode({ text: 'Hidden', bounds: { left: 0, top: 0, right: 0, bottom: 0 } });
    const visible = makeNode({ text: 'Visible' });
    getUiTree.mockResolvedValue({ rotation: 0, nodes: [hidden, visible] });

    const result = (await executeGetUiTree({ visibleOnly: true })) as {
      nodeCount: number;
      nodes: Array<{ text?: string }>;
    };

    expect(result.nodeCount).toBe(1);
    expect(result.nodes[0].text).toBe('Visible');
  });

  it('returns success:false when the bridge throws', async () => {
    getUiTree.mockRejectedValue(new Error('dump failed'));

    const result = (await executeGetUiTree({})) as { success: boolean; error: string };

    expect(result.success).toBe(false);
    expect(result.error).toBe('dump failed');
  });
});
