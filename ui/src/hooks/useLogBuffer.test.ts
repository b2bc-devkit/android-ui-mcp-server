import { describe, expect, it } from 'vitest';
import { appendCappedLines, LOG_LINE_LIMIT } from './useLogBuffer.js';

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
