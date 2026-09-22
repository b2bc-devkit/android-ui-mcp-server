/**
 * `useElapsedSeconds` — the Diagnostics "Time: Ns" counter.
 *
 * Tracks the server-reported `elapsedMs` from the snapshot and extrapolates
 * locally once per second, so the displayed counter keeps ticking between
 * snapshot pushes without stale-ref jumps.
 */

import { useEffect, useRef, useState } from 'react';

/**
 * Hook producing a locally-ticking elapsed-seconds counter.
 *
 * @param elapsedMs - The server-reported elapsed time (resets the baseline).
 * @returns Elapsed whole seconds since setup started.
 */
export function useElapsedSeconds(elapsedMs: number): number {
  const serverElapsedRef = useRef(0);
  const serverElapsedAtRef = useRef(0);
  const [elapsedSec, setElapsedSec] = useState(0);

  useEffect(() => {
    serverElapsedRef.current = Math.max(0, elapsedMs);
    serverElapsedAtRef.current = Date.now();
  }, [elapsedMs]);

  useEffect(() => {
    const timer = setInterval(() => {
      const total = serverElapsedRef.current + (Date.now() - serverElapsedAtRef.current);
      setElapsedSec(Math.max(0, Math.round(total / 1000)));
    }, 1000);
    return () => clearInterval(timer);
  }, []);

  return elapsedSec;
}
