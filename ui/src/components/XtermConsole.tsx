/**
 * `XtermConsole` — a terminal emulator console powered by xterm.js.
 *
 * Renders the diagnostics log as a scrollable terminal with ANSI-colored
 * timestamps and log levels. Supports auto-scroll, clearing, and theme-aware
 * colors.
 */
import type React from 'react';
import { useEffect, useRef } from 'react';
import { Terminal } from '@xterm/xterm';
import { FitAddon } from '@xterm/addon-fit';
import '@xterm/xterm/css/xterm.css';

import type { ParsedLogEntry } from '../types.js';
import { getLogLevelDisplay } from '../utils/phaseHelpers.js';

/** ANSI true-color (24-bit) codes for log level text. */
const LEVEL_FG: Record<string, string> = {
  INFO:     '\x1b[38;2;96;165;250m',
  WARN:     '\x1b[38;2;251;191;36m',
  WARNING:  '\x1b[38;2;251;191;36m',
  ERROR:    '\x1b[38;2;248;113;113m',
  FATAL:    '\x1b[38;2;192;132;252m',
  TERMINAL: '\x1b[38;2;34;211;238m',
  DEBUG:    '\x1b[38;2;74;222;128m'
};

/** Fallback color for unknown log levels. */
const DEFAULT_FG = '\x1b[38;2;148;163;184m';

/**
 * Props for the {@link XtermConsole} component.
 */
export interface XtermConsoleProps {
  /** Translation function for the active locale. */
  t: (key: string) => string;
  /** Parsed log entries to render in the terminal. */
  parsedLogs: ParsedLogEntry[];
  /** Whether auto-scroll to the bottom is enabled. */
  autoScrollEnabled: boolean;
  /** Setter for the auto-scroll toggle. */
  setAutoScrollEnabled: React.Dispatch<React.SetStateAction<boolean>>;
}

/**
 * Renders the diagnostics log as an xterm.js terminal.
 *
 * @param props - The {@link XtermConsoleProps} for the component.
 * @returns The terminal container element.
 */
export function XtermConsole({
  t,
  parsedLogs,
  autoScrollEnabled,
  setAutoScrollEnabled
}: XtermConsoleProps): React.ReactElement {
  const containerRef = useRef<HTMLDivElement | null>(null);
  const terminalRef = useRef<Terminal | null>(null);
  const renderedCountRef = useRef(0);
  const ignoreNextScrollRef = useRef(false);

  // Initialize the terminal once and wire up scroll/resize handlers.
  useEffect(() => {
    if (!containerRef.current) return undefined;

    const terminal = new Terminal({
      scrollback: 10000,
      fontFamily: 'ui-monospace, SFMono-Regular, Menlo, Consolas, monospace',
      fontSize: 14,
      lineHeight: 1.3,
      cursorBlink: false,
      cursorStyle: 'block',
      disableStdin: true,
      convertEol: true,
      rows: 20,
      theme: buildTheme()
    });
    const fitAddon = new FitAddon();

    terminal.loadAddon(fitAddon);
    terminal.open(containerRef.current);
    fitAddon.fit();

    terminalRef.current = terminal;

    const scrollDisposer = terminal.onScroll((newY) => {
      if (ignoreNextScrollRef.current) {
        ignoreNextScrollRef.current = false;
        return;
      }
      const viewport = terminal.rows;
      const bufferLength = terminal.buffer.active.length;
      const isAtBottom = newY >= bufferLength - viewport;
      setAutoScrollEnabled(isAtBottom);
    });

    const resizeObserver = new ResizeObserver(() => {
      fitAddon.fit();
    });
    resizeObserver.observe(containerRef.current);

    return () => {
      scrollDisposer.dispose();
      resizeObserver.disconnect();
      terminal.dispose();
      terminalRef.current = null;
      renderedCountRef.current = 0;
    };
  }, [setAutoScrollEnabled]);

  // React to theme changes and update the terminal theme.
  useEffect(() => {
    const terminal = terminalRef.current;
    if (!terminal) return undefined;

    const updateTheme = () => {
      terminal.options.theme = buildTheme();
    };
    const observer = new MutationObserver(updateTheme);
    observer.observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme'] });
    return () => observer.disconnect();
  }, []);

  // Scroll to bottom whenever auto-scroll is enabled (e.g. toggle turned on).
  useEffect(() => {
    const terminal = terminalRef.current;
    if (!terminal || !autoScrollEnabled) return;
    ignoreNextScrollRef.current = true;
    terminal.scrollToBottom();
  }, [autoScrollEnabled]);

  // Append new log lines and auto-scroll when enabled.
  useEffect(() => {
    const terminal = terminalRef.current;
    if (!terminal) return;

    const formatLine = (entry: ParsedLogEntry): string => {
      const time = `\x1b[38;2;148;163;184m${entry.localizedTime}\x1b[0m`;
      const levelColor = LEVEL_FG[entry.level] || DEFAULT_FG;
      const levelLabel = getLogLevelDisplay(entry.level, t);
      const level = `${levelColor}${levelLabel}\x1b[0m`;
      // Strip the terminal severity prefix from the message body to avoid duplication.
      const message = (entry.message || entry.raw).replace(/^\[(INFO|WARN|WARNING|ERROR|FATAL)\]\s*/, '');
      return `${time} ${level} ${message}`;
    };

    const currentCount = renderedCountRef.current;
    const targetCount = parsedLogs.length;

    if (targetCount < currentCount) {
      terminal.clear();
      renderedCountRef.current = 0;
    }

    if (targetCount > renderedCountRef.current) {
      const newLines = parsedLogs.slice(renderedCountRef.current).map(formatLine);
      const prefix = renderedCountRef.current > 0 ? '\r\n' : '';
      terminal.write(prefix + newLines.join('\r\n'), () => {
        if (autoScrollEnabled) {
          ignoreNextScrollRef.current = true;
          terminal.scrollToBottom();
        }
      });
      renderedCountRef.current = targetCount;
    }
  }, [parsedLogs, autoScrollEnabled, t]);

  return <div ref={containerRef} className="xterm-console" />;
}

/**
 * Builds an xterm.js theme object based on the current `data-theme` attribute.
 *
 * @returns A {@link Terminal} theme object.
 */
function buildTheme() {
  const isDark = document.documentElement.getAttribute('data-theme') === 'dark';
  return {
    background: 'transparent',
    foreground: isDark ? '#e2e8f0' : '#1e293b',
    black: isDark ? '#0f172a' : '#020617',
    red: '#ef4444',
    green: '#22c55e',
    yellow: '#eab308',
    blue: '#3b82f6',
    magenta: '#a855f7',
    cyan: '#06b6d4',
    white: isDark ? '#f8fafc' : '#e2e8f0',
    brightBlack: '#334155',
    brightRed: '#f87171',
    brightGreen: '#4ade80',
    brightYellow: '#facc15',
    brightBlue: '#60a5fa',
    brightMagenta: '#c084fc',
    brightCyan: '#22d3ee',
    brightWhite: '#ffffff'
  };
}
