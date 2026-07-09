import { describe, expect, it } from 'vitest';
import {
  findFirstByXPath,
  isValidSelector,
  isValidXPath,
  queryByXPath,
  resolveSelector,
  selector,
  XPathPatterns,
} from '../../src/ui/selectorEngine.js';

const SAMPLE_XML = `<?xml version="1.0" encoding="UTF-8"?>
<hierarchy rotation="0">
  <node index="0" text="Login" resource-id="com.example:id/loginBtn" class="android.widget.Button"
        content-desc="Login button" clickable="true" enabled="true" bounds="[10,20][110,70]" />
</hierarchy>`;

describe('resolveSelector', () => {
  it('treats // and (/ prefixed strings as raw xpath', () => {
    expect(resolveSelector('//node[@text="X"]')).toMatchObject({
      type: 'xpath',
      xpath: '//node[@text="X"]',
    });
    expect(resolveSelector('(/node)[1]').type).toBe('xpath');
  });

  it('resolves @id:, @desc:, @class:, @text: shorthand', () => {
    expect(resolveSelector('@id:foo')).toMatchObject({
      type: 'resourceId',
      xpath: "//*[@resource-id='foo']",
    });
    expect(resolveSelector('@desc:foo')).toMatchObject({
      type: 'contentDesc',
      xpath: "//*[@content-desc='foo']",
    });
    expect(resolveSelector('@class:android.widget.Button')).toMatchObject({
      type: 'className',
      xpath: "//*[@class='android.widget.Button']",
    });
    expect(resolveSelector('@text:Login')).toMatchObject({
      type: 'text',
      xpath: "//*[@text='Login']",
    });
  });

  it('resolves playwright-style and human-friendly aliases', () => {
    expect(resolveSelector('text=Login').xpath).toBe("//*[@text='Login']");
    expect(resolveSelector('className:Button').type).toBe('className');
    expect(resolveSelector('resourceId:foo').type).toBe('resourceId');
    expect(resolveSelector('contentDesc:foo').type).toBe('contentDesc');
    expect(resolveSelector('id:foo').type).toBe('resourceId');
  });

  it('falls back to implicit text match for plain strings', () => {
    expect(resolveSelector('Login')).toMatchObject({ type: 'text', xpath: "//*[@text='Login']" });
  });

  it('escapes single quotes using concat()', () => {
    const resolved = resolveSelector("@text:It's here");
    expect(resolved.xpath).toContain('concat(');
    expect(resolved.xpath).not.toContain("'It's here'");
  });
});

describe('isValidSelector', () => {
  it('rejects empty/whitespace-only or non-string selectors', () => {
    expect(isValidSelector('')).toBe(false);
    expect(isValidSelector('   ')).toBe(false);
    expect(isValidSelector('anything')).toBe(true);
  });
});

describe('isValidXPath', () => {
  it('accepts syntactically valid xpath', () => {
    expect(isValidXPath('//node[@text="X"]')).toBe(true);
  });

  it('rejects invalid xpath syntax', () => {
    expect(isValidXPath('///[[[')).toBe(false);
  });
});

describe('queryByXPath / findFirstByXPath', () => {
  it('returns matching elements with computed center coordinates', () => {
    const matches = queryByXPath(SAMPLE_XML, "//node[@text='Login']");
    expect(matches).toHaveLength(1);
    expect(matches[0].centerX).toBe(60);
    expect(matches[0].centerY).toBe(45);
    expect(matches[0].node.resourceId).toBe('com.example:id/loginBtn');
  });

  it('returns empty array for non-matching xpath', () => {
    expect(queryByXPath(SAMPLE_XML, "//node[@text='Nope']")).toHaveLength(0);
  });

  it('findFirstByXPath returns null when nothing matches', () => {
    expect(findFirstByXPath(SAMPLE_XML, "//node[@text='Nope']")).toBeNull();
  });
});

describe('SelectorBuilder', () => {
  it('builds combined xpath conditions', () => {
    const xp = selector().byText('OK').byClass('android.widget.Button').clickable().build();
    expect(xp).toBe(`//node[@text='OK' and @class='android.widget.Button' and @clickable='true']`);
  });

  it('builds //node with no conditions', () => {
    expect(selector().build()).toBe('//node');
  });
});

describe('XPathPatterns', () => {
  it('generates expected common patterns', () => {
    expect(XPathPatterns.byText('OK')).toBe(`//node[@text='OK']`);
    expect(XPathPatterns.allClickable()).toBe(`//node[@clickable='true']`);
    expect(XPathPatterns.byIndex(2)).toBe(`//node[@index='2']`);
  });
});
