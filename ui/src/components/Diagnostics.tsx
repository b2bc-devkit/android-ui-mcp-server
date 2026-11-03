/**
 * `Diagnostics` — the Logcat-style console tool window.
 *
 * Composes {@link DiagnosticsStatusBar} (status strip),
 * {@link LogFilterMenu} (per-level log filter), the auto-scroll switch,
 * copy/clear actions, and the lazy-loaded xterm console.
 */
import { Flex, Space, Spin, Switch, Typography } from 'antd';
import type React from 'react';
import { lazy, memo, Suspense, useCallback, useMemo, useState } from 'react';
import type { ParsedLogEntry, SetupStatusLevel, ThemeMode } from '../types.js';
import { DiagnosticsStatusBar } from './DiagnosticsStatusBar.js';
import {
  DEFAULT_LOG_FILTER,
  LogFilterMenu,
  type LogLevelFilterState,
} from './LogFilterMenu.js';
import { LOG_COMPONENT_OTHER } from '../utils/logHelpers.js';
import { Codicon, AppButton, CollapsibleSection, SectionTitle } from './ui/index.js';

// The xterm console pulls in @xterm/* — lazy-load it so it stays out of the
// initial bundle. The fallback keeps the same box height so the layout does
// not jump while the chunk loads.
const XtermConsole = lazy(() =>
  import('./XtermConsole.js').then((m) => ({ default: m.XtermConsole })),
);

/**
 * Props for the {@link Diagnostics} component.
 */
export interface DiagnosticsProps {
  /** Current theme mode (light/dark). */
  themeMode: ThemeMode;
  /** Translation function keyed by UI string key. */
  t: (key: string) => string;
  /** Human-readable channel connection state for display. */
  channelDisplay: string;
  /** Raw channel connection state used for the badge status color. */
  channelState: string;
  /** Human-readable status level label for display. */
  statusLevelDisplay: string;
  /** Raw status level used for the status tag color. */
  statusLevel: SetupStatusLevel;
  /** Human-readable current setup phase label. */
  phaseDisplay: string;
  /** Server-reported elapsed setup time (ms); ticked locally by the status bar. */
  elapsedMs: number;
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
  /** Whether there are any tracked ADB sessions. */
  hasTrackedSessions: boolean;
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
  channelDisplay,
  channelState,
  statusLevelDisplay,
  statusLevel,
  phaseDisplay,
  elapsedMs,
  localizedStatusMessage,
  parsedLogs,
  autoScrollEnabled,
  setAutoScrollEnabled,
  onClearLog,
  onCopyLog,
  isFinished,
  wizardLocked,
  hasTrackedSessions,
  phase,
  collapsed,
  onToggleCollapse,
}: DiagnosticsProps): React.ReactElement => {
  const suppressPhaseStatus = wizardLocked || (hasTrackedSessions && phase === 'waiting-choice');
  const [logFilter, setLogFilter] = useState<LogLevelFilterState>(DEFAULT_LOG_FILTER);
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

  const onAutoScrollChange = useCallback(
    (checked: boolean) => {
      console.debug('[Diagnostics] action: toggle auto-scroll', { enabled: checked });
      setAutoScrollEnabled(checked);
    },
    [setAutoScrollEnabled],
  );

  const onCopyLogClick = useCallback(() => {
    console.debug('[Diagnostics] action: copy log');
    onCopyLog();
  }, [onCopyLog]);

  const onClearLogClick = useCallback(() => {
    console.debug('[Diagnostics] action: clear log');
    onClearLog();
  }, [onClearLog]);

  const filteredLogs = useMemo(() => {
    return parsedLogs.filter((entry) => {
      if (disabledComponents.has(entry.component)) return false;
      const level = entry.level.toUpperCase();
      if (level === 'TRACE') return logFilter.trace;
      if (level === 'DEBUG') return logFilter.debug;
      if (level === 'INFO') return logFilter.info;
      if (level === 'WARN' || level === 'WARNING') return logFilter.warn;
      if (level === 'ERROR' || level === 'FATAL') return logFilter.error;
      // Unknown levels (TERMINAL, etc.) always show.
      return true;
    });
  }, [parsedLogs, logFilter, disabledComponents]);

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
      t={t}
    >
      <DiagnosticsStatusBar
        t={t}
        channelDisplay={channelDisplay}
        channelState={channelState}
        statusLevelDisplay={statusLevelDisplay}
        statusLevel={statusLevel}
        phaseDisplay={phaseDisplay}
        elapsedMs={elapsedMs}
        localizedStatusMessage={localizedStatusMessage}
        suppressPhaseStatus={suppressPhaseStatus}
      />

      <div className="diagnostics-controls">
        <Space size={8} wrap>
          <Typography.Text type="secondary">{t('autoScroll')}</Typography.Text>
          <Switch
            size="small"
            checked={autoScrollEnabled}
            onChange={onAutoScrollChange}
          />
          <LogFilterMenu
            t={t}
            filter={logFilter}
            onToggle={onToggleLevel}
            components={logComponents}
            disabledComponents={disabledComponents}
            onToggleComponent={onToggleComponent}
          />
        </Space>
        <Space size={4}>
          <AppButton size="small" icon={<Codicon name="copy" />} onClick={onCopyLogClick}>
            {t('copyLog')}
          </AppButton>
          <AppButton size="small" danger icon={<Codicon name="trash" />} onClick={onClearLogClick}>
            {t('clearLog')}
          </AppButton>
        </Space>
      </div>

      <div className="diagnostics-console-wrap">
        <Suspense
          fallback={
            <Flex className="xterm-console-placeholder" align="center" justify="center">
              <Spin />
            </Flex>
          }
        >
          <XtermConsole
            t={t}
            parsedLogs={filteredLogs}
            autoScrollEnabled={autoScrollEnabled}
            setAutoScrollEnabled={setAutoScrollEnabled}
            themeMode={themeMode}
          />
        </Suspense>
      </div>
    </CollapsibleSection>
  );
});
