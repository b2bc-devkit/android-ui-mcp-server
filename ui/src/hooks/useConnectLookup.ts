/**
 * `useConnectLookup` — manages the show/hide/fade animation for the
 * "searching for connect endpoint" info alert in the wizard.
 *
 * The alert stays visible for at least `CONNECT_LOOKUP_INFO_MIN_VISIBLE_MS`
 * and then fades out over `CONNECT_LOOKUP_INFO_FADE_OUT_MS`.
 */

import { useEffect, useRef, useState } from 'react';
import { CONNECT_LOOKUP_INFO_FADE_OUT_MS, CONNECT_LOOKUP_INFO_MIN_VISIBLE_MS } from '../types.js';

/**
 * @param showConnectDiscoveryLoading - Whether the lookup loading state is active.
 * @returns An object with:
 *   - `connectLookupInfoVisible` — whether the info alert is currently visible.
 *   - `connectLookupInfoFadingOut` — whether the alert is in its fade-out phase.
 */
export function useConnectLookup(showConnectDiscoveryLoading: boolean) {
  const [connectLookupInfoVisible, setConnectLookupInfoVisible] = useState(false);
  const [connectLookupInfoFadingOut, setConnectLookupInfoFadingOut] = useState(false);
  const connectLookupInfoStartRef = useRef<number | null>(null);
  const connectLookupInfoHideTimeoutRef = useRef<number | null>(null);
  const connectLookupInfoFadeTimeoutRef = useRef<number | null>(null);

  /** Clears all pending hide/fade timers. */
  const clearConnectLookupInfoTimers = () => {
    if (connectLookupInfoHideTimeoutRef.current !== null) {
      window.clearTimeout(connectLookupInfoHideTimeoutRef.current);
      connectLookupInfoHideTimeoutRef.current = null;
    }
    if (connectLookupInfoFadeTimeoutRef.current !== null) {
      window.clearTimeout(connectLookupInfoFadeTimeoutRef.current);
      connectLookupInfoFadeTimeoutRef.current = null;
    }
  };

  // Clean up timers on unmount
  // biome-ignore lint/correctness/useExhaustiveDependencies: clearConnectLookupInfoTimers only uses refs; cleanup-on-unmount
  useEffect(() => {
    return () => {
      clearConnectLookupInfoTimers();
    };
  }, []);

  // Show / hide / fade logic
  // biome-ignore lint/correctness/useExhaustiveDependencies: clearConnectLookupInfoTimers only uses refs; adding it would cause re-render loops
  useEffect(() => {
    if (showConnectDiscoveryLoading) {
      clearConnectLookupInfoTimers();
      if (!connectLookupInfoVisible) {
        setConnectLookupInfoVisible(true);
      }
      if (connectLookupInfoFadingOut) {
        setConnectLookupInfoFadingOut(false);
      }
      if (connectLookupInfoStartRef.current === null) {
        connectLookupInfoStartRef.current = Date.now();
      }
      return;
    }

    if (!connectLookupInfoVisible) {
      connectLookupInfoStartRef.current = null;
      if (connectLookupInfoFadingOut) {
        setConnectLookupInfoFadingOut(false);
      }
      return;
    }

    clearConnectLookupInfoTimers();
    const startedAt = connectLookupInfoStartRef.current ?? Date.now();
    const elapsedMs = Date.now() - startedAt;
    const waitMs = Math.max(0, CONNECT_LOOKUP_INFO_MIN_VISIBLE_MS - elapsedMs);

    connectLookupInfoHideTimeoutRef.current = window.setTimeout(() => {
      setConnectLookupInfoFadingOut(true);
      connectLookupInfoFadeTimeoutRef.current = window.setTimeout(() => {
        setConnectLookupInfoVisible(false);
        setConnectLookupInfoFadingOut(false);
        connectLookupInfoStartRef.current = null;
      }, CONNECT_LOOKUP_INFO_FADE_OUT_MS);
    }, waitMs);

    return () => {
      clearConnectLookupInfoTimers();
    };
  }, [showConnectDiscoveryLoading, connectLookupInfoVisible, connectLookupInfoFadingOut]);

  return {
    connectLookupInfoVisible,
    connectLookupInfoFadingOut,
  };
}
