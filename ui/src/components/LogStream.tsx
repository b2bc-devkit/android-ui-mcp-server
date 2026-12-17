/**
 * `LogStream` — a DOM-rendered diagnostics log view.
 *
 * Replaces the xterm-based console for diagnostics: terminal emulators wrap
 * at cell boundaries, tearing IPs, numbers and words in half. Rendering rows
 * as a CSS grid gives every column a fixed geometry (dim 24h timestamp,
 * fixed-width colored level, tinted component tag) while the message column
 * wraps on word boundaries with a natural hanging indent. Rows use
 * `content-visibility: auto` so even a 1000-line backlog stays cheap.
 *
 * Auto-scroll semantics match the old console: scrolling away from the
 * bottom disables it, scrolling back re-enables it.
 */
import type React from 'react';
import { memo, useEffect, useRef } from 'react';
import type { ParsedLogEntry, ThemeMode } from '../types.js';
import { componentIconName, LOG_COMPONENT_OTHER } from '../utils/logHelpers.js';
import { Codicon } from './ui/index.js';

/** Short fixed-width level labels — stable geometry, color carries meaning. */
const LEVEL_SHORT: Record<string, string> = {
  TRACE: 'TRC',
  DEBUG: 'DBG',
  INFO: 'INF',
  WARN: 'WRN',
  WARNING: 'WRN',
  ERROR: 'ERR',
  FATAL: 'FTL',
  TERMINAL: 'TRM',
};

/** Lowercase css modifier per level for the colored label. */
function levelClass(level: string): string {
  const upper = level.toUpperCase();
  if (upper === 'ERROR' || upper === 'FATAL') return 'is-error';
  if (upper === 'WARN' || upper === 'WARNING') return 'is-warn';
  if (upper === 'INFO') return 'is-info';
  if (upper === 'DEBUG') return 'is-debug';
  if (upper === 'TERMINAL') return 'is-terminal';
  return 'is-trace';
}

const TERMINAL_SEVERITY_PREFIX_RE = /^\[(INFO|WARN|WARNING|ERROR|FATAL)\]\s*/;

/** How close to the bottom (px) a scroll position counts as "at bottom". */
const AT_BOTTOM_THRESHOLD_PX = 24;

/**
 * Props for the {@link LogStream} component.
 */
export interface LogStreamProps {
  /** Translation function for the active locale. */
  t: (key: string) => string;
  /** Parsed log entries to render. */
  parsedLogs: ParsedLogEntry[];
  /** Whether auto-scroll to the bottom is enabled. */
  autoScrollEnabled: boolean;
  /** Setter for the auto-scroll toggle. */
  setAutoScrollEnabled: React.Dispatch<React.SetStateAction<boolean>>;
  /** Current theme mode (light/dark) — reserved for future per-theme tweaks. */
  themeMode: ThemeMode;
}

/**
 * Renders the diagnostics log as a scrolling, word-wrapping grid.
 *
 * @param props - The {@link LogStreamProps} for the component.
 * @returns The log stream element.
 */
export const LogStream = memo(({
  parsedLogs,
  autoScrollEnabled,
  setAutoScrollEnabled,
}: LogStreamProps): React.ReactElement => {
  const scrollRef = useRef<HTMLDivElement | null>(null);
  // Programmatic scrolls must not retrigger the user-scroll handler.
  const programmaticScrollRef = useRef(false);

  // Stick to the bottom while auto-scroll is on.
  useEffect(() => {
    const el = scrollRef.current;
    if (!el || !autoScrollEnabled) return;
    programmaticScrollRef.current = true;
    el.scrollTop = el.scrollHeight;
    // The scroll event fires asynchronously — clear the flag after it settles.
    const handle = requestAnimationFrame(() => {
      programmaticScrollRef.current = false;
    });
    return () => cancelAnimationFrame(handle);
  }, [parsedLogs, autoScrollEnabled]);

  useEffect(() => {
    const el = scrollRef.current;
    if (!el) return undefined;
    const onScroll = () => {
      if (programmaticScrollRef.current) return;
      const atBottom =
        el.scrollHeight - el.scrollTop - el.clientHeight <= AT_BOTTOM_THRESHOLD_PX;
      setAutoScrollEnabled(atBottom);
    };
    el.addEventListener('scroll', onScroll, { passive: true });
    return () => el.removeEventListener('scroll', onScroll);
  }, [setAutoScrollEnabled]);

  return (
    <div ref={scrollRef} className="log-stream">
      {parsedLogs.map((entry) => (
        <LogRow key={entry.id} entry={entry} />
      ))}
    </div>
  );
});

const LogRow = memo(({ entry }: { entry: ParsedLogEntry }): React.ReactElement => {
  const upper = entry.level.toUpperCase();
  const levelLabel = LEVEL_SHORT[upper] ?? upper.slice(0, 3);
  const message = (entry.message || entry.raw).replace(TERMINAL_SEVERITY_PREFIX_RE, '');
  return (
    <div className={`log-row ${levelClass(entry.level)}`}>
      <span className="log-cell-time">{entry.localizedTime}</span>
      <span className={`log-cell-level ${levelClass(entry.level)}`}>{levelLabel}</span>
      <span className="log-cell-component">
        {entry.component === LOG_COMPONENT_OTHER ? (
          ''
        ) : (
          <>
            <Codicon name={componentIconName(entry.component)} className="log-component-icon" />
            {entry.component}
          </>
        )}
      </span>
      <span className="log-cell-message">{message}</span>
    </div>
  );
});
