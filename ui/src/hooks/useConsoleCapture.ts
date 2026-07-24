/**
 * @file Hook that captures browser console output (console.log, console.error,
 * console.warn, console.info, console.debug) and forwards it to the
 * Diagnostics panel so both backend and frontend logs are visible in one place.
 *
 * Each captured message is formatted as `[ISO] [LEVEL] message` to match
 * the backend log format, so {@link parseLogs} can parse it uniformly.
 *
 * The original console methods are preserved — captured messages are still
 * written to the real browser devtools console as well.
 */

import { useEffect, useRef } from 'react';

/** Maximum number of frontend console lines to keep in the buffer. */
const MAX_FRONTEND_LOGS = 500;

interface ConsoleCaptureOptions {
  /** Callback invoked with each formatted log line. */
  onLog: (line: string) => void;
}

/**
 * Intercept console.* methods and forward each call to `onLog`.
 *
 * The hook installs monkey-patches on `console.log`, `console.error`,
 * `console.warn`, `console.info`, and `console.debug` on mount. Each
 * captured call is formatted as `[ISO] [LEVEL] message` (matching the
 * backend log format) and passed to `onLog`. The original methods are
 * restored on unmount.
 *
 * @param onLog - Callback that receives each formatted log line.
 */
export function useConsoleCapture({ onLog }: ConsoleCaptureOptions): void {
  const onLogRef = useRef(onLog);
  onLogRef.current = onLog;

  useEffect(() => {
    const original = {
      log: console.log.bind(console),
      error: console.error.bind(console),
      warn: console.warn.bind(console),
      info: console.info.bind(console),
      debug: console.debug.bind(console),
    };

    const formatArgs = (args: unknown[]): string =>
      args
        .map((arg) => {
          if (typeof arg === 'string') return arg;
          if (arg instanceof Error) return `${arg.name}: ${arg.message}\n${arg.stack || ''}`;
          try {
            return JSON.stringify(arg, null, 2);
          } catch {
            return String(arg);
          }
        })
        .join(' ');

    const intercept = (level: string, originalFn: (...args: unknown[]) => void) => {
      return (...args: unknown[]) => {
        // Always call the original method so devtools still works.
        originalFn(...args);
        const iso = new Date().toISOString();
        const message = formatArgs(args);
        // Defer the callback so a synchronous call during another component's
        // render phase (e.g. console.debug inside useMemo) does not trigger
        // React's "Cannot update a component while rendering" error.
        setTimeout(() => onLogRef.current(`[${iso}] [${level}] ${message}`), 0);
      };
    };

    console.log = intercept('DEBUG', original.log);
    console.error = intercept('ERROR', original.error);
    console.warn = intercept('WARN', original.warn);
    console.info = intercept('INFO', original.info);
    console.debug = intercept('DEBUG', original.debug);

    // Capture unhandled errors and unhandled promise rejections too.
    const onError = (event: ErrorEvent) => {
      const iso = new Date().toISOString();
      const msg = event.error
        ? `${event.error.name}: ${event.error.message}\n${event.error.stack || ''}`
        : event.message || 'Unknown error';
      setTimeout(() => onLogRef.current(`[${iso}] [ERROR] Uncaught exception: ${msg}`), 0);
    };

    const onRejection = (event: PromiseRejectionEvent) => {
      const iso = new Date().toISOString();
      const reason =
        event.reason instanceof Error
          ? `${event.reason.name}: ${event.reason.message}\n${event.reason.stack || ''}`
          : typeof event.reason === 'string'
            ? event.reason
            : JSON.stringify(event.reason);
      setTimeout(() => onLogRef.current(`[${iso}] [ERROR] Unhandled promise rejection: ${reason}`), 0);
    };

    window.addEventListener('error', onError);
    window.addEventListener('unhandledrejection', onRejection);

    return () => {
      console.log = original.log;
      console.error = original.error;
      console.warn = original.warn;
      console.info = original.info;
      console.debug = original.debug;
      window.removeEventListener('error', onError);
      window.removeEventListener('unhandledrejection', onRejection);
    };
  }, []);
}

export { MAX_FRONTEND_LOGS };
