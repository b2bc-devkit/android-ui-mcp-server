import { describe, expect, it } from 'vitest';
import {
  appendCappedLines,
  LOG_LINE_LIMIT,
  longestPrefixAtTail,
  longestPrefixMatch,
  pendingLinesAfterSnapshot,
} from './useLogBuffer.js';

const range = (from: number, to: number) =>
  Array.from({ length: to - from }, (_, i) => `l${from + i}`);

describe('appendCappedLines', () => {
  it('returns prev unchanged when nothing is appended', () => {
    const prev = ['a'];
    expect(appendCappedLines(prev, [])).toBe(prev);
  });

  it('appends below the limit', () => {
    expect(appendCappedLines(['a'], ['b', 'c'])).toEqual(['a', 'b', 'c']);
  });

  it('keeps the newest lines when the limit is exceeded', () => {
    expect(appendCappedLines(range(0, 4), range(4, 6), 5)).toEqual(range(1, 6));
  });

  it('keeps only the tail of an oversized batch', () => {
    expect(appendCappedLines(['a'], range(0, 8), 5)).toEqual(range(3, 8));
  });

  it('defaults to the 1000-line limit', () => {
    const result = appendCappedLines(range(0, LOG_LINE_LIMIT), ['x']);
    expect(result).toHaveLength(LOG_LINE_LIMIT);
    expect(result[0]).toBe('l1');
    expect(result.at(-1)).toBe('x');
  });
});

describe('pendingLinesAfterSnapshot', () => {
  it('drops pending lines already at the tail of the snapshot', () => {
    expect(pendingLinesAfterSnapshot(['a', 'b', 'c'], ['b', 'c'], [])).toEqual([]);
  });

  it('keeps pending lines streamed after the snapshot was built', () => {
    expect(pendingLinesAfterSnapshot(['a', 'b'], ['b', 'c', 'd'], [])).toEqual(['c', 'd']);
    expect(pendingLinesAfterSnapshot(['a', 'b'], ['c'], [])).toEqual(['c']);
  });

  it('drops frontend lines, which are re-merged separately', () => {
    expect(pendingLinesAfterSnapshot(['a'], ['f1', 'b', 'f2'], ['f1', 'f2'])).toEqual(['b']);
  });

  it('keeps everything when the snapshot has no logs', () => {
    expect(pendingLinesAfterSnapshot([], ['a'], [])).toEqual(['a']);
  });
});

/** Quadratic reference implementation of {@link longestPrefixAtTail}. */
function naivePrefixAtTail(pattern: readonly string[], text: readonly string[]): number {
  for (let k = Math.min(pattern.length, text.length); k > 0; k--) {
    const offset = text.length - k;
    let ok = true;
    for (let i = 0; i < k; i++) {
      if (text[offset + i] !== pattern[i]) {
        ok = false;
        break;
      }
    }
    if (ok) return k;
  }
  return 0;
}

describe('longestPrefixAtTail', () => {
  it('handles duplicate lines and partial overlaps', () => {
    expect(longestPrefixAtTail(['a', 'a', 'b'], ['x', 'a', 'a'])).toBe(2);
    expect(longestPrefixAtTail(['a', 'b', 'a', 'b', 'c'], ['a', 'b', 'a', 'b', 'a', 'b'])).toBe(4);
    expect(longestPrefixAtTail(['a', 'a'], ['a', 'a', 'a'])).toBe(2);
    expect(longestPrefixAtTail(['b'], ['a'])).toBe(0);
    expect(longestPrefixAtTail([], ['a'])).toBe(0);
  });

  it('matches the quadratic reference on random inputs', () => {
    let seed = 42;
    const rnd = () => {
      seed = (seed * 1103515245 + 12345) % 2147483648;
      return seed / 2147483648;
    };
    const gen = (n: number) => Array.from({ length: n }, () => `l${Math.floor(rnd() * 3)}`);
    for (let iter = 0; iter < 2000; iter++) {
      const text = gen(Math.floor(rnd() * 12));
      const pattern = gen(Math.floor(rnd() * 12));
      expect(longestPrefixAtTail(pattern, text)).toBe(naivePrefixAtTail(pattern, text));
    }
  });

  it('stays linear on a full 1000-line buffer', () => {
    const text = Array.from({ length: LOG_LINE_LIMIT }, () => 'same');
    const pattern = [...text.slice(0, 999), 'other'];
    expect(longestPrefixAtTail(pattern, text)).toBe(naivePrefixAtTail(pattern, text));
  });
});

describe('longestPrefixMatch', () => {
  it('finds the longest prefix anchored past an earlier duplicate', () => {
    // The naive first-match search would lock onto index 1 (length 1).
    expect(longestPrefixMatch(['l2', 'l3', 'l4'], ['l1', 'l2', 'l1', 'l2', 'l3'])).toEqual({
      start: 3,
      length: 2,
    });
  });

  it('prefers the rightmost of equal-length matches', () => {
    expect(longestPrefixMatch(['a'], ['a', 'x', 'a'])).toEqual({ start: 2, length: 1 });
  });

  it('returns length 0 when nothing matches', () => {
    expect(longestPrefixMatch(['z'], ['a', 'b'])).toEqual({ start: 0, length: 0 });
    expect(longestPrefixMatch([], ['a'])).toEqual({ start: 0, length: 0 });
    expect(longestPrefixMatch(['a'], [])).toEqual({ start: 0, length: 0 });
  });

  it('returns a full-length match on identical inputs', () => {
    expect(longestPrefixMatch(['a', 'b'], ['a', 'b'])).toEqual({ start: 0, length: 2 });
  });
});
