/**
 * `XtermConsole` — a terminal emulator console powered by xterm.js.
 *
 * Renders the diagnostics log as a scrollable terminal with ANSI-colored
 * timestamps and log levels. Supports auto-scroll, clearing, and theme-aware
 * colors.
 */

import { FitAddon } from '@xterm/addon-fit';
import { Terminal } from '@xterm/xterm';
import type React from 'react';
import { useEffect, useRef } from 'react';
import '@xterm/xterm/css/xterm.css';

import type { ParsedLogEntry, ThemeMode } from '../types.js';
import { getLogLevelDisplay } from '../utils/phaseHelpers.js';

const TERMINAL_SEVERITY_PREFIX_RE = /^\[(INFO|WARN|WARNING|ERROR|FATAL)\]\s*/;

/** DOM events that indicate the user is scrolling the terminal viewport. */
const USER_SCROLL_INPUT_EVENTS = ['wheel', 'touchmove', 'keydown'] as const;
/** How long after a user input gesture an xterm scroll event counts as user-driven. */
const USER_SCROLL_INPUT_WINDOW_MS = 300;

/**
 * Clear the terminal, including the cursor row that `Terminal.clear()` keeps.
 *
 * @param terminal - The terminal to clear.
 */
function clearTerminal(terminal: Terminal): void {
  terminal.clear();
  terminal.write('\x1b[2K\r');
}

/** ANSI true-color (24-bit) codes for log level text in dark mode. */
const LEVEL_FG_DARK: Record<string, string> = {
  INFO: '\x1b[38;2;73;176;255m',
  WARN: '\x1b[38;2;245;142;58m',
  WARNING: '\x1b[38;2;245;142;58m',
  ERROR: '\x1b[38;2;245;59;58m',
  FATAL: '\x1b[38;2;149;108;222m',
  TERMINAL: '\x1b[38;2;57;197;207m',
  DEBUG: '\x1b[38;2;0;236;126m',
};

/** ANSI true-color (24-bit) codes for log level text in light mode. */
const LEVEL_FG_LIGHT: Record<string, string> = {
  INFO: '\x1b[38;2;49;124;255m',
  WARN: '\x1b[38;2;245;142;58m',
  WARNING: '\x1b[38;2;245;142;58m',
  ERROR: '\x1b[38;2;209;36;47m',
  FATAL: '\x1b[38;2;149;108;222m',
  TERMINAL: '\x1b[38;2;27;124;131m',
  DEBUG: '\x1b[38;2;0;165;88m',
};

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
  /** Current theme mode (light/dark). */
  themeMode: ThemeMode;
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
  setAutoScrollEnabled,
  themeMode,
}: XtermConsoleProps): React.ReactElement {
  const containerRef = useRef<HTMLDivElement | null>(null);
  const terminalRef = useRef<Terminal | null>(null);
  const renderedCountRef = useRef(0);
  const lastUserScrollInputRef = useRef(0);
  const pointerDownRef = useRef(false);
  const prevThemeModeRef = useRef(themeMode);

  // Initialize the terminal once and wire up scroll/resize handlers.
  // oxlint-disable-next-line react-hooks/exhaustive-deps
  useEffect(() => {
    console.debug('[XtermConsole] effect: initializing terminal');
    if (!containerRef.current) return undefined;

    const terminal = new Terminal({
      scrollback: 10000,
      fontFamily: 'ui-monospace, SFMono-Regular, Menlo, Consolas, monospace',
      fontSize: 12,
      lineHeight: 1.35,
      cursorBlink: false,
      cursorStyle: 'block',
      disableStdin: true,
      convertEol: true,
      rows: 20,
      theme: buildTheme(themeMode),
    });
    const fitAddon = new FitAddon();

    terminal.loadAddon(fitAddon);
    terminal.open(containerRef.current);
    fitAddon.fit();

    terminalRef.current = terminal;

    // xterm fires onScroll for its own viewport moves too (new output
    // while at the bottom, programmatic scrollToBottom). Only scrolls that
    // closely follow a user input gesture (or happen while the scrollbar
    // is being dragged) may change the toggle.
    const container = containerRef.current;
    const markUserScrollInput = () => {
      lastUserScrollInputRef.current = performance.now();
    };
    const onPointerDown = () => {
      pointerDownRef.current = true;
    };
    const onPointerUp = () => {
      pointerDownRef.current = false;
    };
    for (const type of USER_SCROLL_INPUT_EVENTS) {
      container.addEventListener(type, markUserScrollInput, { passive: true });
    }
    container.addEventListener('mousedown', onPointerDown);
    window.addEventListener('mouseup', onPointerUp);

    const scrollDisposer = terminal.onScroll((newY) => {
      const recentInput =
        performance.now() - lastUserScrollInputRef.current <= USER_SCROLL_INPUT_WINDOW_MS;
      if (!pointerDownRef.current && !recentInput) {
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
      console.debug('[XtermConsole] effect: cleaning up terminal');
      scrollDisposer.dispose();
      for (const type of USER_SCROLL_INPUT_EVENTS) {
        container.removeEventListener(type, markUserScrollInput);
      }
      container.removeEventListener('mousedown', onPointerDown);
      window.removeEventListener('mouseup', onPointerUp);
      resizeObserver.disconnect();
      terminal.dispose();
      terminalRef.current = null;
      renderedCountRef.current = 0;
    };
  }, [setAutoScrollEnabled, themeMode]);

  // React to theme changes and update the terminal theme.
  useEffect(() => {
    console.debug('[XtermConsole] effect: theme change', { themeMode });
    const terminal = terminalRef.current;
    if (terminal) {
      terminal.options.theme = buildTheme(themeMode);
    }
  }, [themeMode]);

  // Scroll to bottom whenever auto-scroll is enabled (e.g. toggle turned on).
  useEffect(() => {
    console.debug('[XtermConsole] effect: auto-scroll enabled, scrolling to bottom');
    const terminal = terminalRef.current;
    if (!terminal || !autoScrollEnabled) return;
    terminal.scrollToBottom();
  }, [autoScrollEnabled]);

  // Append new log lines and auto-scroll when enabled.
  useEffect(() => {
    const terminal = terminalRef.current;
    if (!terminal) return;

    if (prevThemeModeRef.current !== themeMode) {
      prevThemeModeRef.current = themeMode;
      clearTerminal(terminal);
      renderedCountRef.current = 0;
    }

    const isDark = themeMode === 'dark';
    const levelFg = isDark ? LEVEL_FG_DARK : LEVEL_FG_LIGHT;
    const defaultFg = isDark ? '\x1b[38;2;142;142;142m' : '\x1b[38;2;125;125;125m';
    const timeColor = isDark ? '\x1b[38;2;114;114;114m' : '\x1b[38;2;161;161;161m';

    const formatLine = (entry: ParsedLogEntry): string => {
      const time = `${timeColor}${entry.localizedTime}\x1b[0m`;
      const levelColor = levelFg[entry.level] || defaultFg;
      const levelLabel = getLogLevelDisplay(entry.level, t);
      const level = `${levelColor}${levelLabel}\x1b[0m`;
      // Strip the terminal severity prefix from the message body to avoid duplication.
      const message = (entry.message || entry.raw).replace(TERMINAL_SEVERITY_PREFIX_RE, '');
      return `${time} ${level} ${message}`;
    };

    const currentCount = renderedCountRef.current;
    const targetCount = parsedLogs.length;

    if (targetCount < currentCount) {
      clearTerminal(terminal);
      renderedCountRef.current = 0;
    }

    if (targetCount > renderedCountRef.current) {
      const newLines = parsedLogs.slice(renderedCountRef.current).map(formatLine);
      const prefix = renderedCountRef.current > 0 ? '\r\n' : '';
      terminal.write(prefix + newLines.join('\r\n'), () => {
        if (autoScrollEnabled) {
          terminal.scrollToBottom();
        }
      });
      renderedCountRef.current = targetCount;
    }
  }, [parsedLogs, autoScrollEnabled, themeMode, t]);

  return <div ref={containerRef} className="xterm-console" />;
}

/**
 * Builds an xterm.js theme object based on the current `data-theme` attribute.
 *
 * @param themeMode - The current theme mode ('light' | 'dark').
 * @returns A {@link Terminal} theme object.
 */
function buildTheme(themeMode: ThemeMode) {
  const isDark = themeMode === 'dark';
  return isDark
    ? {
        background: '#141414',
        foreground: 'rgba(255,255,255,0.9)',
        cursor: '#ffffff',
        black: '#484f58',
        red: '#ff7b72',
        green: '#3fb950',
        yellow: '#d29922',
        blue: '#58a6ff',
        magenta: '#bc8cff',
        cyan: '#39c5cf',
        white: '#b1bac4',
        brightBlack: '#6e7681',
        brightRed: '#ffa198',
        brightGreen: '#56d364',
        brightYellow: '#e3b341',
        brightBlue: '#79c0ff',
        brightMagenta: '#d2a8ff',
        brightCyan: '#56d4dd',
        brightWhite: '#ffffff',
      }
    : {
        background: '#fcfcfc',
        foreground: '#191919',
        cursor: '#000000',
        black: '#24292f',
        red: '#cf222e',
        green: '#116329',
        yellow: '#4d2d00',
        blue: '#0969da',
        magenta: '#8250df',
        cyan: '#1b7c83',
        white: '#6e7781',
        brightBlack: '#57606a',
        brightRed: '#a40e26',
        brightGreen: '#1a7f37',
        brightYellow: '#633c01',
        brightBlue: '#218bff',
        brightMagenta: '#a475f9',
        brightCyan: '#3192aa',
        brightWhite: '#8c959f',
      };
}
