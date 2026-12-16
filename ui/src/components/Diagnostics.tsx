/**
 * `Diagnostics` — the Logcat-style console tool window.
 *
 * Compressed to two rows per the design audit: the section header carries
 * the icon actions (auto-scroll toggle, copy, clear) and a single filter
 * row underneath hosts the free-text filter plus the level/component menus.
 * The transient setup status strip only renders while setup is actually in
 * progress — in steady state the uptime/IPC telemetry lives in the bottom
 * status bar, so repeating it here would be noise. The log itself renders
 * as a word-wrapping DOM grid ({@link LogStream}).
 */
import { Input } from 'antd';
import type React from 'react';
import { memo, useCallback, useMemo, useState } from 'react';
import type { ParsedLogEntry, SetupStatusLevel, ThemeMode } from '../types.js';
import { DiagnosticsStatusBar } from './DiagnosticsStatusBar.js';
import {
  DEFAULT_LOG_FILTER,
  LogFilterMenu,
  type LogLevelFilterState,
} from './LogFilterMenu.js';
import { LOG_COMPONENT_OTHER } from '../utils/logHelpers.js';
import { LogStream } from './LogStream.js';
import { Codicon, CollapsibleSection, IconButton, SectionTitle } from './ui/index.js';

const FILTER_ALLOW_CLEAR = { clearIcon: <Codicon name="close" /> } as const;

/**
 * Props for the {@link Diagnostics} component.
 */
export interface DiagnosticsProps {
  /** Current theme mode (light/dark). */
  themeMode: ThemeMode;
  /** Translation function keyed by UI string key. */
  t: (key: string) => string;
  /** Human-readable status level label for display. */
  statusLevelDisplay: string;
  /** Raw status level used for the status tag color. */
  statusLevel: SetupStatusLevel;
  /** Human-readable current setup phase label. */
  phaseDisplay: string;
  /** Localized current status message. */
  localizedStatusMessage: string;
  /** Parsed log entries to render in the console. */
  parsedLogs: ParsedLogEntry[];
  /** Whether auto-scrolling of the console is enabled. */
  autoScrollEnabled: boolean;
  setAutoScrollEnabled: React.Dispatch<React.SetStateAction<boolean>>;
  /** Handler that clears the console log. */
  onClearLog: () => void;
  /** Handler that copies the console log to the clipboard. */
  onCopyLog: () => void;
  /** Whether the setup has reached a finished/completed phase. */
  isFinished: boolean;
  /** Whether the wizard is locked because sessions are active. */
  wizardLocked: boolean;
  /** Current setup phase value (used to suppress status during waiting-choice). */
  phase: string;
  /** Whether the section body is currently collapsed. */
  collapsed: boolean;
  /** Callback invoked when the user clicks the collapse/expand toggle. */
  onToggleCollapse: () => void;
}

/**
 * Diagnostics panel of the admin UI.
 *
 * @param props - The {@link DiagnosticsProps} for the component.
 * @returns The diagnostics tool window element.
 */
export const Diagnostics = memo(({
  themeMode,
  t,
  statusLevelDisplay,
  statusLevel,
  phaseDisplay,
  localizedStatusMessage,
  parsedLogs,
  autoScrollEnabled,
  setAutoScrollEnabled,
  onClearLog,
  onCopyLog,
  isFinished,
  wizardLocked,
  phase,
  collapsed,
  onToggleCollapse,
}: DiagnosticsProps): React.ReactElement => {
  // The strip is transient operational telemetry — it appears while a
  // pairing/setup operation runs (or on warn/error) and disappears in
  // steady state, where IPC state and uptime already live in the window's
  // bottom status bar. `init` counts as steady state here: the backend
  // keeps reporting it until the first pairing flow starts, so it is the
  // de-facto idle phase rather than a transient one.
  const suppressPhaseStatus =
    wizardLocked ||
    (statusLevel === 'info' &&
      (phase === 'init' ||
        phase === 'waiting-choice' ||
        phase === 'completed' ||
        phase === 'finished'));
  const [logFilter, setLogFilter] = useState<LogLevelFilterState>(DEFAULT_LOG_FILTER);
  const [filterText, setFilterText] = useState('');
  /// Components hidden by the user — every component starts visible, so the
  /// state tracks *disabled* tags and newly observed components are on by
  /// default without any explicit seeding.
  const [disabledComponents, setDisabledComponents] = useState<ReadonlySet<string>>(
    () => new Set<string>(),
  );

  /// Component tags observed in the log so far, sorted alphabetically with
  /// the untagged `other` bucket last. Derived from the unfiltered list so a
  /// hidden component stays in the menu and can be re-enabled.
  const logComponents = useMemo(() => {
    const seen = new Set<string>();
    for (const entry of parsedLogs) seen.add(entry.component);
    return [...seen].toSorted((a, b) => {
      if (a === LOG_COMPONENT_OTHER) return 1;
      if (b === LOG_COMPONENT_OTHER) return -1;
      return a.localeCompare(b);
    });
  }, [parsedLogs]);

  const onToggleLevel = useCallback((key: keyof LogLevelFilterState, checked: boolean) => {
    console.debug('[Diagnostics] action: toggle log filter', { key, checked });
    setLogFilter((prev) => ({ ...prev, [key]: checked }));
  }, []);

  const onToggleComponent = useCallback((component: string, checked: boolean) => {
    console.debug('[Diagnostics] action: toggle component filter', { component, checked });
    setDisabledComponents((prev) => {
      const next = new Set(prev);
      if (checked) {
        next.delete(component);
      } else {
        next.add(component);
      }
      return next;
    });
  }, []);

  const onFilterTextChange = useCallback((e: React.ChangeEvent<HTMLInputElement>) => {
    setFilterText(e.target.value);
  }, []);

  const onAutoScrollToggle = useCallback(() => {
    console.debug('[Diagnostics] action: toggle auto-scroll', { enabled: !autoScrollEnabled });
    setAutoScrollEnabled((prev) => !prev);
  }, [autoScrollEnabled, setAutoScrollEnabled]);

  const onCopyLogClick = useCallback(() => {
    console.debug('[Diagnostics] action: copy log');
    onCopyLog();
  }, [onCopyLog]);

  const onClearLogClick = useCallback(() => {
    console.debug('[Diagnostics] action: clear log');
    onClearLog();
  }, [onClearLog]);

  const filteredLogs = useMemo(() => {
    const needle = filterText.trim().toLowerCase();
    return parsedLogs.filter((entry) => {
      if (disabledComponents.has(entry.component)) return false;
      const level = entry.level.toUpperCase();
      if (level === 'TRACE' && !logFilter.trace) return false;
      if (level === 'DEBUG' && !logFilter.debug) return false;
      if (level === 'INFO' && !logFilter.info) return false;
      if ((level === 'WARN' || level === 'WARNING') && !logFilter.warn) return false;
      if ((level === 'ERROR' || level === 'FATAL') && !logFilter.error) return false;
      if (needle) {
        const haystack = `${entry.message}\n${entry.raw}\n${entry.component}`.toLowerCase();
        if (!haystack.includes(needle)) return false;
      }
      return true;
    });
  }, [parsedLogs, logFilter, disabledComponents, filterText]);

  return (
    <CollapsibleSection
      className="is-fill diagnostics-section"
      title={
        <SectionTitle
          icon={
            isFinished ? <Codicon name="pass-filled" /> : <Codicon name="sync" spin />
          }
          iconTone={isFinished ? 'success' : 'sync'}
        >
          {t('diagnostics')}
        </SectionTitle>
      }
      collapsed={collapsed}
      onToggle={onToggleCollapse}
      extra={
        <>
          <IconButton
            tone={autoScrollEnabled ? 'accent' : 'default'}
            icon={<Codicon name="arrow-down" />}
            onClick={onAutoScrollToggle}
            title={t('autoScroll')}
            className={autoScrollEnabled ? 'is-toggled-on' : ''}
          />
          <IconButton
            icon={<Codicon name="copy" />}
            onClick={onCopyLogClick}
            title={t('copyLog')}
          />
          <IconButton
            tone="danger"
            icon={<Codicon name="trash" />}
            onClick={onClearLogClick}
            title={t('clearLog')}
            className="diagnostics-clear-btn"
          />
        </>
      }
      t={t}
    >
      {!suppressPhaseStatus && (
        <DiagnosticsStatusBar
          t={t}
          statusLevelDisplay={statusLevelDisplay}
          statusLevel={statusLevel}
          phaseDisplay={phaseDisplay}
          localizedStatusMessage={localizedStatusMessage}
        />
      )}

      <div className="diagnostics-controls">
        <Input
          className="diagnostics-filter-input"
          size="small"
          allowClear={FILTER_ALLOW_CLEAR}
          prefix={<Codicon name="search" />}
          placeholder={t('filterLogsPlaceholder')}
          value={filterText}
          onChange={onFilterTextChange}
        />
        <LogFilterMenu
          t={t}
          filter={logFilter}
          onToggle={onToggleLevel}
          components={logComponents}
          disabledComponents={disabledComponents}
          onToggleComponent={onToggleComponent}
        />
      </div>

      <div className="diagnostics-console-wrap">
        <LogStream
          t={t}
          parsedLogs={filteredLogs}
          autoScrollEnabled={autoScrollEnabled}
          setAutoScrollEnabled={setAutoScrollEnabled}
          themeMode={themeMode}
        />
      </div>
    </CollapsibleSection>
  );
});
