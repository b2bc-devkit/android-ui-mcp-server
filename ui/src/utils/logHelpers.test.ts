import { describe, expect, it } from 'vitest';
import {
  parseLogs,
  parseLogsIncremental,
  type ParsedLogsCache,
} from './logHelpers.js';

const t = (key: string) => key;
const fmt = (template: string, params: Record<string, string | number>) =>
  Object.entries(params).reduce(
    (acc, [k, v]) => acc.replace(`{${k}}`, String(v)),
    template,
  );

const line = (i: number) => `[2026-05-12T10:00:0${i % 10}.000Z] [INFO] message ${i}`;

describe('logHelpers.parseLogsIncremental', () => {
  it('returns the same cache object when logs identity is unchanged', () => {
    const logs = [line(0), line(1)];
    const cache: ParsedLogsCache = {
      logs,
      parsed: parseLogs(logs, 'en-US', t, fmt),
    };
    expect(parseLogsIncremental(cache, logs, 'en-US', t, fmt)).toBe(cache);
  });

  it('reuses parsed entries on a pure append', () => {
    const prev = [line(0), line(1)];
    const cache: ParsedLogsCache = {
      logs: prev,
      parsed: parseLogs(prev, 'en-US', t, fmt),
    };
    const next = [...prev, line(2)];
    const result = parseLogsIncremental(cache, next, 'en-US', t, fmt);

    expect(result.logs).toBe(next);
    expect(result.parsed).toHaveLength(3);
    // Prefix entries are reused verbatim (same object references).
    expect(result.parsed[0]).toBe(cache.parsed[0]);
    expect(result.parsed[1]).toBe(cache.parsed[1]);
    expect(result.parsed[2].raw).toBe(line(2));
    expect(result.parsed[2].id).toBe(`2-${line(2).length}`);
  });

  it('drops head lines and re-numbers ids when the cap drains oldest', () => {
    const prev = [line(0), line(1), line(2), line(3)];
    const cache: ParsedLogsCache = {
      logs: prev,
      parsed: parseLogs(prev, 'en-US', t, fmt),
    };
    // Cap drains two head lines, two new lines appended.
    const next = [...prev.slice(2), line(4), line(5)];
    const result = parseLogsIncremental(cache, next, 'en-US', t, fmt);

    expect(result.parsed).toHaveLength(4);
    expect(result.parsed.map((entry) => entry.raw)).toEqual(next);
    // ids reflect the NEW indices, not the old ones.
    expect(result.parsed[0].id).toBe(`0-${line(2).length}`);
    expect(result.parsed[1].id).toBe(`1-${line(3).length}`);
    expect(result.parsed[2].id).toBe(`2-${line(4).length}`);
    expect(result.parsed[3].id).toBe(`3-${line(5).length}`);
  });

  it('parses only the appended tail at the cap boundary', () => {
    const prev = Array.from({ length: 10 }, (_, i) => line(i));
    const cache: ParsedLogsCache = {
      logs: prev,
      parsed: parseLogs(prev, 'en-US', t, fmt),
    };
    const next = [...prev.slice(3), line(10), line(11), line(12)];
    const result = parseLogsIncremental(cache, next, 'en-US', t, fmt);

    expect(result.parsed.map((entry) => entry.raw)).toEqual(next);
    // Reused entries keep their parsed content (localized fields intact).
    expect(result.parsed[0].level).toBe('INFO');
    expect(result.parsed[0].localizedTime).not.toBe('--:--:--');
  });

  it('falls back to a full parse when nothing overlaps', () => {
    const prev = [line(0), line(1)];
    const cache: ParsedLogsCache = {
      logs: prev,
      parsed: parseLogs(prev, 'en-US', t, fmt),
    };
    const next = [line(8), line(9)];
    const result = parseLogsIncremental(cache, next, 'en-US', t, fmt);

    expect(result.parsed).toHaveLength(2);
    expect(result.parsed.map((entry) => entry.raw)).toEqual(next);
  });

  it('handles a partial overlap (prefix kept, middle diverged)', () => {
    const prev = [line(0), line(1), line(2)];
    const cache: ParsedLogsCache = {
      logs: prev,
      parsed: parseLogs(prev, 'en-US', t, fmt),
    };
    const next = [line(0), line(1), line(7), line(8)];
    const result = parseLogsIncremental(cache, next, 'en-US', t, fmt);

    expect(result.parsed).toHaveLength(4);
    expect(result.parsed[0]).toBe(cache.parsed[0]);
    expect(result.parsed[1]).toBe(cache.parsed[1]);
    expect(result.parsed.map((entry) => entry.raw)).toEqual(next);
  });

  it('reuses the longest overlap after a ring shift with duplicated lines', () => {
    const prev = [line(0), line(1), line(0), line(1), line(2)];
    const parsed = parseLogs(prev, 'en-US', t, fmt);
    // Marker mutations prove these cache entries are reused, not re-parsed.
    parsed[3].message = 'REUSED-1';
    parsed[4].message = 'REUSED-2';
    const cache: ParsedLogsCache = { logs: prev, parsed };
    // Ring shift drops 3 head lines, one new line appended.
    const next = [...prev.slice(3), line(3)];
    const result = parseLogsIncremental(cache, next, 'en-US', t, fmt);

    expect(result.parsed.map((entry) => entry.raw)).toEqual(next);
    // `next[0]` === `line(1)` also occurs at cache index 1 — the old
    // first-match search picked it and re-parsed almost everything.
    expect(result.parsed[0].message).toBe('REUSED-1');
    expect(result.parsed[1].message).toBe('REUSED-2');
  });

  it('clears parsed entries when logs are emptied', () => {
    const prev = [line(0)];
    const cache: ParsedLogsCache = {
      logs: prev,
      parsed: parseLogs(prev, 'en-US', t, fmt),
    };
    const result = parseLogsIncremental(cache, [], 'en-US', t, fmt);
    expect(result.parsed).toEqual([]);
  });
});
