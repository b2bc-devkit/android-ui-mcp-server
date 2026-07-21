import { describe, expect, it } from 'vitest';
import { README_FILENAME_RE } from './packageApp.mjs';

describe('packageApp.README_FILENAME_RE', () => {
  it('matches README.md', () => {
    expect(README_FILENAME_RE.test('README.md')).toBe(true);
  });

  it('matches README.<lang>.md', () => {
    expect(README_FILENAME_RE.test('README.pl.md')).toBe(true);
    expect(README_FILENAME_RE.test('README.de.md')).toBe(true);
    expect(README_FILENAME_RE.test('README.zh.md')).toBe(true);
  });

  it('does not match non-README files', () => {
    expect(README_FILENAME_RE.test('CHANGELOG.md')).toBe(false);
    expect(README_FILENAME_RE.test('AGENTS.md')).toBe(false);
    expect(README_FILENAME_RE.test('readme.md')).toBe(false);
  });

  it('does not match README with uppercase region', () => {
    expect(README_FILENAME_RE.test('README.en-US.md')).toBe(false);
  });

  it('does not match README without .md extension', () => {
    expect(README_FILENAME_RE.test('README.txt')).toBe(false);
    expect(README_FILENAME_RE.test('README')).toBe(false);
  });
});
