import {
  CheckCircleFilled,
  ClockCircleOutlined,
  CopyOutlined,
  DeleteOutlined,
  DownOutlined,
  PushpinFilled,
  PushpinOutlined,
  SyncOutlined,
} from '@ant-design/icons';
import type { MenuProps } from 'antd';
import { Badge, Button, Checkbox, Divider, Dropdown, Space, Switch, Tag, Typography } from 'antd';
import type React from 'react';
import { lazy, Suspense, useCallback, useMemo, useState } from 'react';
import type { ParsedLogEntry, SetupStatusLevel, ThemeMode } from '../types.js';
import { levelColor } from '../utils/phaseHelpers.js';
import { AppButton } from './AppButton.js';
import { CollapsibleSection } from './CollapsibleSection.js';

// The xterm console pulls in @xterm/* — lazy-load it so it stays out of the
// initial bundle. The fallback keeps the same box height so the layout does
// not jump while the chunk loads.
const XtermConsole = lazy(() =>
  import('./XtermConsole.js').then((m) => ({ default: m.XtermConsole })),
);

/** Log level filter state — each level can be toggled independently. */
interface LogLevelFilterState {
  trace: boolean;
  debug: boolean;
  info: boolean;
  warn: boolean;
  error: boolean;
}

const DEFAULT_LOG_FILTER: LogLevelFilterState = {
  trace: false,
  debug: false,
  info: true,
  warn: true,
  error: true,
};

const FULL_WIDTH_STYLE: React.CSSProperties = { width: '100%' };
const SPACE_BETWEEN_STYLE: React.CSSProperties = {
  width: '100%',
  justifyContent: 'space-between',
};
const CLICK_TRIGGER: Array<'click' | 'hover' | 'contextMenu'> = ['click'];

/**
 * Props for the {@link Diagnostics} component.
 */
export interface DiagnosticsProps {
  /** Current theme mode (light/dark). */
  themeMode: ThemeMode;
  /** Translation function keyed by UI string key. */
  t: (key: string) => string;
  /** Whether the diagnostics panel is pinned (sticky). */
  isDiagnosticsPinned: boolean;
  setIsDiagnosticsPinned: React.Dispatch<React.SetStateAction<boolean>>;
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
  /** Elapsed time in seconds since setup started. */
  elapsedSec: number;
  /** Configured setup timeout in milliseconds. */
  timeoutMs: number;
  /** Current timestamp (ms) used for countdown calculations. */
  nowMs: number;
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
 * Renders the right-hand diagnostics card containing the status header
 * (success/spinner icon, status level tag, channel badge, phase display,
 * pin toggle button), the elapsed time and localized status message,
 * console controls (auto-scroll toggle, log level checkboxes [INFO/WARN/ERROR],
 * copy log, clear log), and the xterm.js-based scrollable console log with
 * timestamped, level-colored entries.
 *
 * @param props - The {@link DiagnosticsProps} for the component.
 * @returns The diagnostics card element.
 */
export function Diagnostics({
  themeMode,
  t,
  isDiagnosticsPinned,
  setIsDiagnosticsPinned,
  channelDisplay,
  channelState,
  statusLevelDisplay,
  statusLevel,
  phaseDisplay,
  elapsedSec,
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
}: DiagnosticsProps): React.ReactElement {
  const diagnosticsPinLabel = t(isDiagnosticsPinned ? 'unpin' : 'pin');
  const suppressPhaseStatus = wizardLocked || (hasTrackedSessions && phase === 'waiting-choice');
  const [logFilter, setLogFilter] = useState<LogLevelFilterState>(DEFAULT_LOG_FILTER);

  const onPinToggle = useCallback(() => {
    console.debug('[Diagnostics] action: toggle pin');
    setIsDiagnosticsPinned((prev) => !prev);
  }, [setIsDiagnosticsPinned]);

  const toggleLogFilter = useCallback(
    (key: keyof LogLevelFilterState) => (checked: boolean) => {
      console.debug('[Diagnostics] action: toggle log filter', { key, checked });
      setLogFilter((prev) => ({ ...prev, [key]: checked }));
    },
    [],
  );

  const onToggleTrace = useCallback(
    (e: { target: { checked: boolean } }) => toggleLogFilter('trace')(e.target.checked),
    [toggleLogFilter],
  );
  const onToggleDebug = useCallback(
    (e: { target: { checked: boolean } }) => toggleLogFilter('debug')(e.target.checked),
    [toggleLogFilter],
  );
  const onToggleInfo = useCallback(
    (e: { target: { checked: boolean } }) => toggleLogFilter('info')(e.target.checked),
    [toggleLogFilter],
  );
  const onToggleWarn = useCallback(
    (e: { target: { checked: boolean } }) => toggleLogFilter('warn')(e.target.checked),
    [toggleLogFilter],
  );
  const onToggleError = useCallback(
    (e: { target: { checked: boolean } }) => toggleLogFilter('error')(e.target.checked),
    [toggleLogFilter],
  );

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

  const filterKey = `${logFilter.trace}-${logFilter.debug}-${logFilter.info}-${logFilter.warn}-${logFilter.error}`;

  const filterMenuItems: MenuProps['items'] = useMemo(
    () => [
      {
        key: 'trace',
        label: (
          <Checkbox
            checked={logFilter.trace}
            onChange={onToggleTrace}
            className="log-filter-checkbox log-filter-checkbox-trace"
          >
            {t('logFilterTrace')}
          </Checkbox>
        ),
      },
      {
        key: 'debug',
        label: (
          <Checkbox
            checked={logFilter.debug}
            onChange={onToggleDebug}
            className="log-filter-checkbox log-filter-checkbox-debug"
          >
            {t('logFilterDebug')}
          </Checkbox>
        ),
      },
      {
        key: 'info',
        label: (
          <Checkbox
            checked={logFilter.info}
            onChange={onToggleInfo}
            className="log-filter-checkbox log-filter-checkbox-info"
          >
            {t('logFilterInfo')}
          </Checkbox>
        ),
      },
      {
        key: 'warn',
        label: (
          <Checkbox
            checked={logFilter.warn}
            onChange={onToggleWarn}
            className="log-filter-checkbox log-filter-checkbox-warn"
          >
            {t('logFilterWarn')}
          </Checkbox>
        ),
      },
      {
        key: 'error',
        label: (
          <Checkbox
            checked={logFilter.error}
            onChange={onToggleError}
            className="log-filter-checkbox log-filter-checkbox-error"
          >
            {t('logFilterError')}
          </Checkbox>
        ),
      },
    ],
    [logFilter, t, onToggleTrace, onToggleDebug, onToggleInfo, onToggleWarn, onToggleError],
  );

  const filterDropdownMenu = useMemo(() => ({ items: filterMenuItems }), [filterMenuItems]);

  const activeFilterCount =
    (logFilter.trace ? 1 : 0) +
    (logFilter.debug ? 1 : 0) +
    (logFilter.info ? 1 : 0) +
    (logFilter.warn ? 1 : 0) +
    (logFilter.error ? 1 : 0);

  const filteredLogs = useMemo(() => {
    return parsedLogs.filter((entry) => {
      const level = entry.level.toUpperCase();
      if (level === 'TRACE') return logFilter.trace;
      if (level === 'DEBUG') return logFilter.debug;
      if (level === 'INFO') return logFilter.info;
      if (level === 'WARN' || level === 'WARNING') return logFilter.warn;
      if (level === 'ERROR' || level === 'FATAL') return logFilter.error;
      // Unknown levels (TERMINAL, etc.) always show.
      return true;
    });
  }, [parsedLogs, logFilter]);

  return (
    <CollapsibleSection
      className={`diagnostics-section ${isDiagnosticsPinned ? 'is-sticky' : ''}`}
      title={
        <Space>
          {isFinished ? (
            <CheckCircleFilled className="section-title-icon section-title-icon-success" />
          ) : (
            <SyncOutlined spin className="section-title-icon section-title-icon-sync" />
          )}
          {t('diagnostics')}
        </Space>
      }
      collapsed={collapsed}
      onToggle={onToggleCollapse}
      t={t}
      extra={
        <AppButton
          className={`pin-toggle-btn ${isDiagnosticsPinned ? 'is-pinned' : ''}`}
          type="default"
          size="small"
          icon={isDiagnosticsPinned ? <PushpinFilled /> : <PushpinOutlined />}
          onClick={onPinToggle}
          aria-label={diagnosticsPinLabel}
          title={diagnosticsPinLabel}
        >
          {diagnosticsPinLabel}
        </AppButton>
      }
    >
      <Space direction="vertical" size={10} style={FULL_WIDTH_STYLE}>
        <Space style={SPACE_BETWEEN_STYLE} wrap align="center">
          <Space wrap>
            <Tag
              color={statusLevel === 'error' ? 'red' : statusLevel === 'warn' ? 'orange' : 'blue'}
            >
              {statusLevelDisplay}
            </Tag>
            <Badge
              status={
                levelColor(channelState.toUpperCase()) as
                  | 'success'
                  | 'processing'
                  | 'error'
                  | 'default'
                  | 'warning'
              }
              text={`${t('channel')}: ${channelDisplay}`}
            />
            {!suppressPhaseStatus && (
              <Typography.Text type="secondary">
                {t('phase')}: {phaseDisplay}
              </Typography.Text>
            )}
          </Space>
          <Typography.Text>
            <ClockCircleOutlined /> {t('time')}: {elapsedSec}s
          </Typography.Text>
        </Space>

        <Divider className="diagnostics-separator" />

        {!suppressPhaseStatus && <Typography.Text strong>{localizedStatusMessage}</Typography.Text>}

        <Space style={SPACE_BETWEEN_STYLE} wrap>
          <Space size={8} wrap>
            <Typography.Text>{t('autoScroll')}</Typography.Text>
            <Switch
              size="small"
              checked={autoScrollEnabled}
              onChange={onAutoScrollChange}
              checkedChildren={t('on')}
              unCheckedChildren={t('off')}
            />
            <Dropdown menu={filterDropdownMenu} trigger={CLICK_TRIGGER} placement="bottomLeft">
              <Button size="small" type="default">
                {t('logFilter')} ({activeFilterCount}/5) <DownOutlined />
              </Button>
            </Dropdown>
          </Space>
          <Space size={4}>
            <AppButton size="small" icon={<CopyOutlined />} onClick={onCopyLogClick}>
              {t('copyLog')}
            </AppButton>
            <AppButton size="small" danger icon={<DeleteOutlined />} onClick={onClearLogClick}>
              {t('clearLog')}
            </AppButton>
          </Space>
        </Space>

        <Suspense fallback={<div className="xterm-console-placeholder" />}>
          <XtermConsole
            key={filterKey}
            t={t}
            parsedLogs={filteredLogs}
            autoScrollEnabled={autoScrollEnabled}
            setAutoScrollEnabled={setAutoScrollEnabled}
            themeMode={themeMode}
          />
        </Suspense>
      </Space>
    </CollapsibleSection>
  );
}
