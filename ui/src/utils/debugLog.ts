/**
 * Conditional debug logger.
 *
 * `console.debug` output is captured by `useConsoleCapture` and mirrored into
 * the Diagnostics console, so unconditional debug logging on hot paths
 * (per-event, per-invoke, per-pointer-move) floods both the devtools console
 * and the log view. `debugLog` only forwards to `console.debug` in dev builds
 * or when the debug flag is set:
 *
 * ```js
 * localStorage.setItem('androidMcp.debug', '1'); // then reload
 * ```
 *
 * Errors and warnings must keep using `console.error` / `console.warn`.
 */

/** `localStorage` key enabling debug logging in production builds. */
export const DEBUG_LOG_STORAGE_KEY = 'androidMcp.debug';

function readDebugFlag(): boolean {
  try {
    return globalThis.localStorage?.getItem(DEBUG_LOG_STORAGE_KEY) === '1';
  } catch {
    return false;
  }
}

const debugEnabled: boolean = import.meta.env.DEV || readDebugFlag();

/**
 * Whether {@link debugLog} forwards to `console.debug`.
 *
 * @returns `true` in dev builds or when the debug flag is set.
 */
export function isDebugLogEnabled(): boolean {
  return debugEnabled;
}

/**
 * `console.debug` gated by {@link isDebugLogEnabled}.
 *
 * @param args - Arguments forwarded to `console.debug`.
 */
export function debugLog(...args: unknown[]): void {
  if (debugEnabled) console.debug(...args);
}
