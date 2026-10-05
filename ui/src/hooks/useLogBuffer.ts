/**
 * `useLogBuffer` — the Diagnostics log state, kept outside the snapshot.
 *
 * Owns three pieces of state:
 * - `logs` — the rendered log lines (max {@link LOG_LINE_LIMIT}).
 * - a frontend-only buffer of `console.*` captures (via
 *   {@link useConsoleCapture}) so browser log lines survive server snapshot
 *   replacements (server pushes only contain server-side logs).
 * - a pending queue: streamed lines are collected in a ref and flushed into
 *   `logs` once per animation frame (with a timer fallback for hidden
 *   windows, where `requestAnimationFrame` is paused), so a burst of log
 *   events costs one render instead of one render per line.
 */

import { useCallback, useEffect, useRef, useState } from 'react';
import { useConsoleCapture } from './useConsoleCapture.js';

/** Maximum number of log lines kept for the Diagnostics console. */
export const LOG_LINE_LIMIT = 1000;
/** Maximum number of buffered frontend (console-captured) lines. */
const FRONTEND_LOG_LIMIT = 500;
/** Flush deadline used when `requestAnimationFrame` does not fire. */
const FLUSH_FALLBACK_MS = 100;

/**
 * Append `lines` to `prev`, keeping only the newest `limit` entries.
 *
 * @param prev - Existing lines.
 * @param lines - Lines to append.
 * @param limit - Maximum resulting length.
 * @returns A new array (or `prev` when `lines` is empty).
 */
export function appendCappedLines(
  prev: readonly string[],
  lines: readonly string[],
  limit: number = LOG_LINE_LIMIT,
): string[] {
  if (lines.length === 0) return prev as string[];
  const total = prev.length + lines.length;
  if (total <= limit) return [...prev, ...lines];
  if (lines.length >= limit) return lines.slice(lines.length - limit);
  return [...prev.slice(total - limit), ...lines];
}

/**
 * Pending streamed lines still missing from a server log array.
 *
 * A snapshot's log array may predate some already-queued streamed lines.
 * Frontend lines are dropped (they are re-merged from their own buffer),
 * then the longest prefix of the remaining pending lines that matches the
 * tail of `serverLogs` is treated as already included.
 *
 * @param serverLogs - Server log array from a snapshot.
 * @param pending - Queued streamed lines (server and frontend).
 * @param frontendLines - Buffered frontend lines.
 * @returns The pending server lines newer than `serverLogs`.
 */
export function pendingLinesAfterSnapshot(
  serverLogs: readonly string[],
  pending: readonly string[],
  frontendLines: readonly string[],
): string[] {
  if (pending.length === 0) return [];
  const frontend = new Set(frontendLines);
  const server = pending.filter((line) => !frontend.has(line));
  const matched = longestPrefixAtTail(server, serverLogs);
  return matched === 0 ? server : server.slice(matched);
}

/** KMP failure function for `pattern`. */
function kmpFailure(pattern: readonly string[]): Int32Array {
  const m = pattern.length;
  const failure = new Int32Array(m);
  for (let i = 1, k = 0; i < m; i++) {
    while (k > 0 && pattern[i] !== pattern[k]) k = failure[k - 1];
    if (pattern[i] === pattern[k]) k++;
    failure[i] = k;
  }
  return failure;
}

/**
 * Length of the longest prefix of `pattern` that is a suffix of `text`
 * (KMP failure function, O(pattern + text)).
 *
 * @param pattern - Lines whose prefix is searched for.
 * @param text - Lines whose tail must match.
 * @returns The matched prefix length.
 */
export function longestPrefixAtTail(
  pattern: readonly string[],
  text: readonly string[],
): number {
  const m = pattern.length;
  if (m === 0 || text.length === 0) return 0;
  const failure = kmpFailure(pattern);
  // Only the last `m` lines of `text` can contribute to the match.
  let k = 0;
  for (let i = Math.max(0, text.length - m); i < text.length; i++) {
    while (k > 0 && (k === m || text[i] !== pattern[k])) k = failure[k - 1];
    if (text[i] === pattern[k]) k++;
  }
  return k;
}

/**
 * Longest prefix of `pattern` occurring anywhere in `text` (KMP,
 * O(pattern + text)). Returns the rightmost longest match — for ring-buffer
 * resyncs the reused region is anchored at the tail, so a later `start`
 * means more head lines were dropped.
 *
 * @param pattern - Lines whose prefix is searched for.
 * @param text - Lines scanned for the match.
 * @returns `{ start, length }` of the match; `length: 0` when no prefix occurs.
 */
export function longestPrefixMatch(
  pattern: readonly string[],
  text: readonly string[],
): { start: number; length: number } {
  const m = pattern.length;
  if (m === 0 || text.length === 0) return { start: 0, length: 0 };
  const failure = kmpFailure(pattern);
  let best = { start: 0, length: 0 };
  let k = 0;
  for (let i = 0; i < text.length; i++) {
    while (k > 0 && (k === m || text[i] !== pattern[k])) k = failure[k - 1];
    if (text[i] === pattern[k]) k++;
    if (k > 0 && (k > best.length || (k === best.length && i - k + 1 > best.start))) {
      best = { start: i - k + 1, length: k };
    }
  }
  return best;
}

/**
 * Return value of {@link useLogBuffer}.
 */
export interface LogBuffer {
  /** Current log lines (server + frontend, max {@link LOG_LINE_LIMIT}). */
  logs: string[];
  /** Queue one streamed log line; flushed in batches. */
  appendLog: (line: string) => void;
  /** Replace the log with a fresh server log array merged with frontend lines. */
  replaceServerLogs: (serverLogs: string[]) => void;
  /** Merge server-side log lines with buffered frontend lines (max 1000). */
  mergeFrontendLogs: (serverLogs: string[]) => string[];
  /** Drop all log lines (rendered, pending and buffered frontend lines). */
  clearLogs: () => void;
}

/**
 * Hook owning the Diagnostics log state.
 *
 * @returns The {@link LogBuffer} bundle.
 */
export function useLogBuffer(): LogBuffer {
  const [logs, setLogs] = useState<string[]>([]);
  const frontendLogsRef = useRef<string[]>([]);
  const pendingRef = useRef<string[]>([]);
  const rafRef = useRef<number | null>(null);
  const timeoutRef = useRef<ReturnType<typeof setTimeout> | null>(null);

  const cancelScheduledFlush = useCallback(() => {
    if (rafRef.current !== null) {
      cancelAnimationFrame(rafRef.current);
      rafRef.current = null;
    }
    if (timeoutRef.current !== null) {
      clearTimeout(timeoutRef.current);
      timeoutRef.current = null;
    }
  }, []);

  const flush = useCallback(() => {
    cancelScheduledFlush();
    const pending = pendingRef.current;
    if (pending.length === 0) return;
    pendingRef.current = [];
    setLogs((prev) => appendCappedLines(prev, pending));
  }, [cancelScheduledFlush]);

  const appendLog = useCallback(
    (line: string) => {
      const pending = pendingRef.current;
      pending.push(line);
      if (pending.length > LOG_LINE_LIMIT) pending.splice(0, pending.length - LOG_LINE_LIMIT);
      if (rafRef.current === null && typeof requestAnimationFrame === 'function') {
        rafRef.current = requestAnimationFrame(flush);
      }
      if (timeoutRef.current === null) {
        timeoutRef.current = setTimeout(flush, FLUSH_FALLBACK_MS);
      }
    },
    [flush],
  );

  useEffect(() => cancelScheduledFlush, [cancelScheduledFlush]);

  // Intercept console.log/error/warn/info/debug and forward each call to the
  // Diagnostics panel so frontend errors are visible alongside backend logs.
  useConsoleCapture({
    onLog: (line) => {
      frontendLogsRef.current = appendCappedLines(
        frontendLogsRef.current,
        [line],
        FRONTEND_LOG_LIMIT,
      );
      appendLog(line);
    },
  });

  const mergeFrontendLogs = useCallback(
    (serverLogs: string[]) => appendCappedLines(serverLogs, frontendLogsRef.current),
    [],
  );

  // Buffered frontend lines are re-merged, and queued server lines newer
  // than the snapshot stay pending for the scheduled flush.
  const replaceServerLogs = useCallback(
    (serverLogs: string[]) => {
      const newer = pendingLinesAfterSnapshot(
        serverLogs,
        pendingRef.current,
        frontendLogsRef.current,
      );
      pendingRef.current = newer;
      if (newer.length === 0) cancelScheduledFlush();
      setLogs(mergeFrontendLogs(serverLogs));
    },
    [cancelScheduledFlush, mergeFrontendLogs],
  );

  const clearLogs = useCallback(() => {
    cancelScheduledFlush();
    pendingRef.current = [];
    frontendLogsRef.current = [];
    setLogs([]);
  }, [cancelScheduledFlush]);

  return { logs, appendLog, replaceServerLogs, mergeFrontendLogs, clearLogs };
}
