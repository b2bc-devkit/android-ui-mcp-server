import { describe, expect, it } from 'vitest';
import { escapeRegex, formatJson, formatTemplate } from './formatHelpers.js';

describe('formatHelpers.escapeRegex', () => {
  it('escapes regex metacharacters', () => {
    expect(escapeRegex('a.b*c+d')).toBe('a\\.b\\*c\\+d');
    expect(escapeRegex('[group]')).toBe('\\[group\\]');
    expect(escapeRegex('{n}')).toBe('\\{n\\}');
    expect(escapeRegex('(cap)')).toBe('\\(cap\\)');
    expect(escapeRegex('a/b\\c')).toBe('a/b\\\\c');
  });

  it('leaves alphanumeric characters unchanged', () => {
    expect(escapeRegex('abc123')).toBe('abc123');
  });

  it('handles empty string', () => {
    expect(escapeRegex('')).toBe('');
  });

  it('escapes all metacharacters', () => {
    // oxlint-disable-next-line no-template-curly-in-string
    const allMetachars = '.*+?^${}()|[]\\';
    const escaped = escapeRegex(allMetachars);
    // Every metacharacter should be preceded by a backslash — verify by
    // checking that the escaped string, when used as a RegExp, matches only
    // the literal original string.
    const re = new RegExp(`^${escaped}$`);
    expect(re.test(allMetachars)).toBe(true);
    expect(re.test('different')).toBe(false);
  });
});

describe('formatHelpers.formatTemplate', () => {
  it('replaces placeholders with values', () => {
    expect(formatTemplate('Hello {name}!', { name: 'World' })).toBe('Hello World!');
  });

  it('replaces multiple placeholders', () => {
    expect(formatTemplate('{a}+{b}={c}', { a: 1, b: 2, c: 3 })).toBe('1+2=3');
  });

  it('replaces missing keys with empty string', () => {
    expect(formatTemplate('Hello {name}!', {})).toBe('Hello !');
  });

  it('handles numeric values', () => {
    expect(formatTemplate('Count: {n}', { n: 42 })).toBe('Count: 42');
  });

  it('leaves non-placeholder text unchanged', () => {
    expect(formatTemplate('No placeholders here', {})).toBe('No placeholders here');
  });

  it('handles empty template', () => {
    expect(formatTemplate('', { a: 1 })).toBe('');
  });

  it('only matches word characters in placeholders', () => {
    // {a-b} is not a valid placeholder (hyphen is not \w).
    expect(formatTemplate('{a-b}', { 'a-b': 'x', a: 'y' })).toBe('{a-b}');
  });
});

describe('formatHelpers.formatJson', () => {
  it('serializes objects with indentation', () => {
    const result = formatJson({ a: 1, b: 'two' });
    expect(result).toContain('"a": 1');
    expect(result).toContain('"b": "two"');
  });

  it('truncates long string values', () => {
    const longString = 'x'.repeat(300);
    const result = formatJson({ value: longString }, 50);
    const parsed = JSON.parse(result) as { value: string };
    expect(parsed.value).toContain('…(300)');
    expect(parsed.value.length).toBeLessThan(longString.length);
  });

  it('does not truncate short strings', () => {
    const result = formatJson({ value: 'short' });
    expect(result).toContain('"short"');
  });

  it('handles nested objects', () => {
    const result = formatJson({ outer: { inner: 'value' } });
    expect(result).toContain('"inner": "value"');
  });

  it('handles arrays', () => {
    const result = formatJson([1, 2, 3]);
    expect(result).toContain('1');
    expect(result).toContain('3');
  });

  it('handles null and undefined', () => {
    expect(formatJson(null)).toBe('null');
    // undefined becomes undefined in JSON.stringify.
  });

  it('uses default max length of 200', () => {
    const longString = 'y'.repeat(201);
    const result = formatJson({ value: longString });
    const parsed = JSON.parse(result) as { value: string };
    expect(parsed.value).toContain('…(201)');
  });
});
