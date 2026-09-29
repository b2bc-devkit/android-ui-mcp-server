/**
 * `useNowUntil` — a local clock that only ticks while a deadline is pending.
 *
 * Countdown widgets use it instead of a global app-level tick so only the
 * component rendering the countdown re-renders, and only until it expires.
 */

import { useLayoutEffect, useState } from 'react';

/**
 * Hook returning the current time, refreshed every `intervalMs` until
 * `deadlineMs` passes.
 *
 * The clock is re-read in a layout effect whenever the deadline changes, so
 * the first painted countdown frame never uses a time captured at mount.
 *
 * @param deadlineMs - Epoch ms to tick towards, or `null` for no ticking.
 * @param intervalMs - Tick interval in ms.
 * @returns The current epoch ms (as of the last tick).
 */
export function useNowUntil(deadlineMs: number | null, intervalMs = 250): number {
  const [nowMs, setNowMs] = useState(() => Date.now());

  useLayoutEffect(() => {
    if (deadlineMs === null) return;
    let interval: ReturnType<typeof setInterval> | undefined;
    const tick = () => {
      const now = Date.now();
      setNowMs(now);
      if (now >= deadlineMs && interval !== undefined) {
        clearInterval(interval);
        interval = undefined;
      }
    };
    tick();
    if (Date.now() < deadlineMs) interval = setInterval(tick, intervalMs);
    return () => {
      if (interval !== undefined) clearInterval(interval);
    };
  }, [deadlineMs, intervalMs]);

  return nowMs;
}
