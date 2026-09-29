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

  // A server log array already contains every server line streamed before it
  // was built, and buffered frontend lines are re-merged, so pending lines
  // are superseded.
  const replaceServerLogs = useCallback(
    (serverLogs: string[]) => {
      cancelScheduledFlush();
      pendingRef.current = [];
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
