import { describe, expect, it } from 'vitest';
import {
  buildNavBar,
  detectEol,
  getLangCode,
  injectNavBar,
  removeNavBar,
} from './injectReadmeLangNav.mjs';

describe('injectReadmeLangNav.getLangCode', () => {
  it('returns "en" for README.md', () => {
    expect(getLangCode('README.md')).toBe('en');
  });

  it('extracts language code from README.<lang>.md', () => {
    expect(getLangCode('README.pl.md')).toBe('pl');
    expect(getLangCode('README.de.md')).toBe('de');
    expect(getLangCode('README.zh.md')).toBe('zh');
  });

  it('returns null for non-README files', () => {
    expect(getLangCode('CHANGELOG.md')).toBeNull();
    expect(getLangCode('readme.md')).toBeNull();
    expect(getLangCode('README.txt')).toBeNull();
    expect(getLangCode('README.en-US.md')).toBeNull(); // uppercase region not matched
  });
});

describe('injectReadmeLangNav.detectEol', () => {
  it('detects LF', () => {
    expect(detectEol('line1\nline2\n')).toBe('\n');
  });

  it('detects CRLF', () => {
    expect(detectEol('line1\r\nline2\r\n')).toBe('\r\n');
  });

  it('defaults to LF when no line endings present', () => {
    expect(detectEol('single line')).toBe('\n');
  });

  it('detects CRLF even with mixed endings (first wins)', () => {
    // detectEol checks `includes('\r\n')` — CRLF detected if any CRLF present.
    expect(detectEol('line1\r\nline2\n')).toBe('\r\n');
  });
});

describe('injectReadmeLangNav.buildNavBar', () => {
  const readmes = [
    { filename: 'README.md', langCode: 'en' },
    { filename: 'README.pl.md', langCode: 'pl' },
    { filename: 'README.de.md', langCode: 'de' },
  ];

  it('bolds the current language', () => {
    const bar = buildNavBar(readmes, 'en', '\n');
    expect(bar).toContain('**[English](README.md)**');
    expect(bar).not.toContain('**[Polski](README.pl.md)**');
  });

  it('joins all languages with " | "', () => {
    const bar = buildNavBar(readmes, 'pl', '\n');
    expect(bar).toContain('[English](README.md) | ');
    expect(bar).toContain('**[Polski](README.pl.md)**');
    expect(bar).toContain(' | [Deutsch](README.de.md)');
  });

  it('wraps with markers and uses given EOL', () => {
    const bar = buildNavBar(readmes, 'en', '\r\n');
    expect(bar.startsWith('<!-- LANG_NAV_START -->\r\n')).toBe(true);
    expect(bar.endsWith('\r\n<!-- LANG_NAV_END -->')).toBe(true);
  });

  it('falls back to langCode when label missing', () => {
    const exotic = [{ filename: 'README.xx.md', langCode: 'xx' }];
    const bar = buildNavBar(exotic, 'xx', '\n');
    expect(bar).toContain('[xx](README.xx.md)');
  });
});

describe('injectReadmeLangNav.removeNavBar', () => {
  it('returns content unchanged when no markers present', () => {
    const content = '# Title\n\nbody';
    expect(removeNavBar(content)).toBe(content);
  });

  it('removes the nav bar block and trailing blank line', () => {
    const content =
      '# Title\n\n<!-- LANG_NAV_START -->\n[English](README.md)\n<!-- LANG_NAV_END -->\n\nbody';
    const cleaned = removeNavBar(content);
    expect(cleaned).not.toContain('LANG_NAV_START');
    expect(cleaned).not.toContain('LANG_NAV_END');
    expect(cleaned.startsWith('# Title')).toBe(true);
  });

  it('handles CRLF line endings', () => {
    const content =
      '# Title\r\n\r\n<!-- LANG_NAV_START -->\r\n[English](README.md)\r\n<!-- LANG_NAV_END -->\r\n\r\nbody';
    const cleaned = removeNavBar(content);
    expect(cleaned).not.toContain('LANG_NAV');
    expect(cleaned.startsWith('# Title')).toBe(true);
  });

  it('leaves content intact if only start marker present (unterminated)', () => {
    const content = '# Title\n\n<!-- LANG_NAV_START -->\nbody';
    expect(removeNavBar(content)).toBe(content);
  });
});

describe('injectReadmeLangNav.injectNavBar', () => {
  const readmes = [
    { filename: 'README.md', langCode: 'en' },
    { filename: 'README.pl.md', langCode: 'pl' },
  ];

  it('inserts nav bar after H1 + blank line', () => {
    const content = '# Android UI MCP Server\n\nSome intro text.';
    const navBar = buildNavBar(readmes, 'en', '\n');
    const result = injectNavBar(content, navBar, '\n');
    expect(result).toContain('<!-- LANG_NAV_START -->');
    expect(result).toContain('**[English](README.md)**');
    // Nav bar appears after H1 + blank line, before the intro.
    const h1End = result.indexOf('Server\n\n') + 'Server\n\n'.length;
    const navStart = result.indexOf('<!-- LANG_NAV_START -->');
    expect(navStart).toBe(h1End);
  });

  it('is idempotent — running twice produces the same output', () => {
    const content = '# Android UI MCP Server\n\nSome intro text.';
    const navBar = buildNavBar(readmes, 'en', '\n');
    const once = injectNavBar(content, navBar, '\n');
    const twice = injectNavBar(once, navBar, '\n');
    expect(twice).toBe(once);
  });

  it('replaces existing nav bar (fixes positioning)', () => {
    const content =
      '# Title\n\nold intro\n\n<!-- LANG_NAV_START -->\n[Old](README.md)\n<!-- LANG_NAV_END -->\n\nbody';
    const navBar = buildNavBar(readmes, 'en', '\n');
    const result = injectNavBar(content, navBar, '\n');
    // Old nav bar removed, new one inserted right after H1.
    expect(result).not.toContain('[Old](README.md)');
    expect(result).toContain('**[English](README.md)**');
    const h1End = result.indexOf('Title\n\n') + 'Title\n\n'.length;
    const navStart = result.indexOf('<!-- LANG_NAV_START -->');
    expect(navStart).toBe(h1End);
  });

  it('prepends nav bar when no H1 present', () => {
    const content = 'Just some text without a title.';
    const navBar = buildNavBar(readmes, 'en', '\n');
    const result = injectNavBar(content, navBar, '\n');
    expect(result.startsWith('<!-- LANG_NAV_START -->')).toBe(true);
    expect(result).toContain('Just some text without a title.');
  });
});
