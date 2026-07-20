/**
 * `useConsole` — manages the diagnostics console auto-scroll state.
 *
 * Tracks whether auto-scroll is enabled. The actual rendering and scrolling
 * is now handled by the xterm.js-based console component.
 */

import { useState } from 'react';

/**
 * @returns An object with:
 *   - `autoScrollEnabled` — whether auto-scroll is active.
 *   - `setAutoScrollEnabled` — setter for auto-scroll.
 */
export function useConsole() {
  // Keep the newest diagnostic entries visible by default; users can disable
  // auto-scroll when they want to inspect earlier entries.
  const [autoScrollEnabled, setAutoScrollEnabled] = useState(true);

  return {
    autoScrollEnabled,
    setAutoScrollEnabled,
  };
}
