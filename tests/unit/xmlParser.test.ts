import { describe, expect, it } from 'vitest';
import {
  findByClassName,
  findByContentDesc,
  findByResourceId,
  findByText,
  findByTextContains,
  findClickable,
  flattenUiTree,
  parseUiXml,
} from '../../src/ui/xmlParser.js';

const SAMPLE_XML = `<?xml version="1.0" encoding="UTF-8"?>
<hierarchy rotation="0">
  <node index="0" text="" resource-id="" class="android.widget.FrameLayout" package="com.example.app"
        content-desc="" checkable="false" checked="false" clickable="false" enabled="true"
        focusable="false" focused="false" scrollable="false" long-clickable="false" password="false"
        selected="false" bounds="[0,0][1080,1920]">
    <node index="0" text="Hello World" resource-id="com.example.app:id/greeting" class="android.widget.TextView"
          package="com.example.app" content-desc="" checkable="false" checked="false" clickable="false"
          enabled="true" focusable="false" focused="false" scrollable="false" long-clickable="false"
          password="false" selected="false" bounds="[100,200][900,300]" />
    <node index="1" text="" resource-id="com.example.app:id/submit" class="android.widget.Button"
          package="com.example.app" content-desc="Submit button" checkable="false" checked="false"
          clickable="true" enabled="true" focusable="true" focused="false" scrollable="false"
          long-clickable="false" password="false" selected="false" bounds="[100,400][900,500]" />
  </node>
</hierarchy>`;

describe('parseUiXml', () => {
  it('parses rotation and root nodes', () => {
    const tree = parseUiXml(SAMPLE_XML);
    expect(tree.rotation).toBe(0);
    expect(tree.nodes).toHaveLength(1);
  });

  it('parses nested children with attributes and computed bounds/center', () => {
    const tree = parseUiXml(SAMPLE_XML);
    const flat = flattenUiTree(tree.nodes);
    // root + 2 children
    expect(flat).toHaveLength(3);

    const greeting = flat.find((n) => n.text === 'Hello World');
    expect(greeting).toBeDefined();
    expect(greeting?.resourceId).toBe('com.example.app:id/greeting');
    expect(greeting?.bounds).toEqual({ left: 100, top: 200, right: 900, bottom: 300 });
    expect(greeting?.center).toEqual({ x: 500, y: 250 });
    expect(greeting?.visible).toBe(true);
  });

  it('returns empty tree for malformed/empty xml', () => {
    const tree = parseUiXml('<not-hierarchy/>');
    expect(tree).toEqual({ rotation: 0, nodes: [] });
  });
});

describe('search helpers', () => {
  const tree = parseUiXml(SAMPLE_XML);

  it('findByText matches exact text only', () => {
    expect(findByText(tree.nodes, 'Hello World')).toHaveLength(1);
    expect(findByText(tree.nodes, 'Hello')).toHaveLength(0);
  });

  it('findByTextContains matches substrings', () => {
    expect(findByTextContains(tree.nodes, 'World')).toHaveLength(1);
  });

  it('findByResourceId matches exact or suffix id', () => {
    expect(findByResourceId(tree.nodes, 'com.example.app:id/submit')).toHaveLength(1);
    expect(findByResourceId(tree.nodes, 'submit')).toHaveLength(1);
    expect(findByResourceId(tree.nodes, 'missing')).toHaveLength(0);
  });

  it('findByClassName matches exact or suffix class', () => {
    expect(findByClassName(tree.nodes, 'android.widget.Button')).toHaveLength(1);
    expect(findByClassName(tree.nodes, 'Button')).toHaveLength(1);
  });

  it('findByContentDesc matches exact content-desc', () => {
    expect(findByContentDesc(tree.nodes, 'Submit button')).toHaveLength(1);
    expect(findByContentDesc(tree.nodes, 'nope')).toHaveLength(0);
  });

  it('findClickable returns only clickable+enabled nodes', () => {
    const clickable = findClickable(tree.nodes);
    expect(clickable).toHaveLength(1);
    expect(clickable[0].resourceId).toBe('com.example.app:id/submit');
  });
});
