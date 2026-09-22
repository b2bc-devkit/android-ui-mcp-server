/**
 * `useLogBuffer` — the frontend console log buffer.
 *
 * Captures browser `console.*` calls via {@link useConsoleCapture} into a
 * dedicated ref so frontend log lines survive server snapshot replacements
 * (server pushes only contain server-side logs). Exposes a `mergeFrontendLogs`
 * helper used wherever a fresh server log array is applied.
 */

import { useCallback, useRef } from 'react';
import type { Snapshot } from '../types.js';
import { useConsoleCapture } from './useConsoleCapture.js';

/**
 * Return value of {@link useLogBuffer}.
 */
export interface LogBuffer {
  /** Merge server-side log lines with buffered frontend lines (max 1000). */
  mergeFrontendLogs: (serverLogs: string[]) => string[];
  /** Drop all buffered frontend lines. */
  clearFrontendLogs: () => void;
}

/**
 * Hook owning the frontend log buffer.
 *
 * @param setSnapshot - Snapshot state setter (console lines are appended to
 *   `snapshot.logs` as they arrive).
 * @returns The {@link LogBuffer} bundle.
 */
export function useLogBuffer(
  setSnapshot: React.Dispatch<React.SetStateAction<Snapshot>>,
): LogBuffer {
  // Frontend log lines (captured by useConsoleCapture) are stored separately
  // so they can be re-merged into the snapshot whenever the server pushes a
  // new diagnostic-snapshot (which only contains server-side logs and would
  // otherwise overwrite/erase the frontend logs).
  const frontendLogsRef = useRef<string[]>([]);

  // Intercept console.log/error/warn/info/debug and forward each call to the
  // Diagnostics panel so frontend errors are visible alongside backend logs.
  useConsoleCapture({
    onLog: (line) => {
      frontendLogsRef.current = [...frontendLogsRef.current, line].slice(-500);
      setSnapshot((prev) => ({
        ...prev,
        logs: [...prev.logs, line].slice(-1000),
      }));
    },
  });

  const mergeFrontendLogs = useCallback(
    (serverLogs: string[]) => [...serverLogs, ...frontendLogsRef.current].slice(-1000),
    [],
  );

  const clearFrontendLogs = useCallback(() => {
    frontendLogsRef.current = [];
  }, []);

  return { mergeFrontendLogs, clearFrontendLogs };
}
