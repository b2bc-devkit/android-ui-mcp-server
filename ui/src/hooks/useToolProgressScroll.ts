/**
 * `useToolProgressScroll` — manages the tool calls history scroll behavior.
 *
 * Tracks whether auto-scroll is enabled, provides a ref for the
 * SimpleBar scroll container, and scrolls to the bottom whenever
 * new tool progress entries arrive (if auto-scroll is active).
 *
 * This is the same pattern as `useConsole` for the diagnostics console.
 */

import { useEffect, useRef, useState } from 'react';
import type SimpleBarCore from 'simplebar-core';
import type { ToolProgressEntry } from '../types.js';

/**
 * @param toolProgress - The current list of tool progress entries.
 * @returns An object with:
 *   - `autoScrollEnabled` — whether auto-scroll is active.
 *   - `setAutoScrollEnabled` — setter for auto-scroll.
 *   - `toolProgressSimpleBarRef` — ref to attach to the `<SimpleBar>` component.
 *   - `onToolProgressScroll` — scroll event handler that toggles auto-scroll
 *     based on whether the user is near the bottom.
 *   - `scrollToolProgressToBottom` — function to scroll to the bottom.
 */
export function useToolProgressScroll(toolProgress: ToolProgressEntry[] | undefined) {
  const [autoScrollEnabled, setAutoScrollEnabled] = useState(true);
  const toolProgressSimpleBarRef = useRef<SimpleBarCore | null>(null);

  /** Scrolls the tool progress container to the bottom. */
  const scrollToolProgressToBottom = () => {
    const scrollElement = toolProgressSimpleBarRef.current?.getScrollElement?.();
    if (!scrollElement) return;
    scrollElement.scrollTop = scrollElement.scrollHeight;
  };

  /**
   * Scroll event handler — disables auto-scroll when the user scrolls
   * away from the bottom, and re-enables it when they scroll back.
   */
  const onToolProgressScroll = (event: Event) => {
    const target = event.target as HTMLElement | null;
    if (!target) return;
    const distanceFromBottom = target.scrollHeight - target.scrollTop - target.clientHeight;
    const atBottom = distanceFromBottom <= 8;
    setAutoScrollEnabled(atBottom);
  };

  // Auto-scroll to bottom when new entries arrive (if enabled)
  // biome-ignore lint/correctness/useExhaustiveDependencies: toolProgress is an intentional trigger; scrollToolProgressToBottom only uses refs
  useEffect(() => {
    if (!autoScrollEnabled) return;
    scrollToolProgressToBottom();
  }, [autoScrollEnabled, toolProgress]);

  return {
    autoScrollEnabled,
    setAutoScrollEnabled,
    toolProgressSimpleBarRef,
    onToolProgressScroll,
    scrollToolProgressToBottom,
  };
}
