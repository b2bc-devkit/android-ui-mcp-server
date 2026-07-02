/**
 * `useConsole` — manages the diagnostics console scroll behavior.
 *
 * Tracks whether auto-scroll is enabled, provides a ref for the
 * SimpleBar scroll container, and scrolls to the bottom whenever
 * new log entries arrive (if auto-scroll is active).
 */

import { useEffect, useRef, useState } from 'react';
import type SimpleBarCore from 'simplebar-core';
import type { ParsedLogEntry } from '../types.js';

/**
 * @param parsedLogs - The current list of parsed log entries.
 * @returns An object with:
 *   - `autoScrollEnabled` — whether auto-scroll is active.
 *   - `setAutoScrollEnabled` — setter for auto-scroll.
 *   - `consoleSimpleBarRef` — ref to attach to the `<SimpleBar>` component.
 *   - `onConsoleScroll` — scroll event handler that toggles auto-scroll
 *     based on whether the user is near the bottom.
 */
export function useConsole(parsedLogs: ParsedLogEntry[]) {
  const [autoScrollEnabled, setAutoScrollEnabled] = useState(true);
  const consoleSimpleBarRef = useRef<SimpleBarCore | null>(null);

  /** Scrolls the console container to the bottom. */
  const scrollConsoleToBottom = () => {
    const scrollElement = consoleSimpleBarRef.current?.getScrollElement?.();
    if (!scrollElement) return;
    scrollElement.scrollTop = scrollElement.scrollHeight;
  };

  /**
   * Scroll event handler — disables auto-scroll when the user scrolls
   * away from the bottom, and re-enables it when they scroll back.
   */
  const onConsoleScroll = (event: Event) => {
    const target = event.target as HTMLElement | null;
    if (!target) return;
    const distanceFromBottom = target.scrollHeight - target.scrollTop - target.clientHeight;
    const atBottom = distanceFromBottom <= 8;
    setAutoScrollEnabled(atBottom);
  };

  // Auto-scroll to bottom when new logs arrive (if enabled)
  useEffect(() => {
    if (!autoScrollEnabled) return;
    scrollConsoleToBottom();
  }, [autoScrollEnabled, parsedLogs]);

  return {
    autoScrollEnabled,
    setAutoScrollEnabled,
    consoleSimpleBarRef,
    onConsoleScroll,
    scrollConsoleToBottom
  };
}
