import type React from 'react';
import { Badge, Button, Divider, Space, Switch, Tag, Typography } from 'antd';
import {
  CheckCircleFilled,
  CopyOutlined,
  DeleteOutlined,
  PushpinFilled,
  PushpinOutlined,
  SyncOutlined
} from '@ant-design/icons';
import SimpleBar from 'simplebar-react';
import type SimpleBarCore from 'simplebar-core';
import { CollapsibleSection } from './CollapsibleSection.js';
import type { ParsedLogEntry, SetupStatusLevel } from '../types.js';
import { getLogLevelDisplay, levelColor, logBadgeColor, severityBadgeColor } from '../utils/phaseHelpers.js';

/**
 * Props for the {@link Diagnostics} component.
 */
export interface DiagnosticsProps {
  /** Translation function keyed by UI string key. */
  t: (key: string) => string;
  /** Whether the diagnostics panel is pinned (sticky). */
  isDiagnosticsPinned: boolean;
  setIsDiagnosticsPinned: React.Dispatch<React.SetStateAction<boolean>>;
  /** Human-readable socket connection state for display. */
  socketDisplay: string;
  /** Raw socket connection state used for the badge status color. */
  socketState: string;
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
  /** Ref to the console SimpleBar instance for scroll control. */
  consoleSimpleBarRef: React.RefObject<SimpleBarCore | null>;
  /** Scroll handler attached to the console scrollable node. */
  onConsoleScroll: (event: Event) => void;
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
  /** Callback that scrolls the console to the bottom. */
  scrollConsoleToBottom: () => void;
  /** Whether the section body is currently collapsed. */
  collapsed: boolean;
  /** Callback invoked when the user clicks the collapse/expand toggle. */
  onToggleCollapse: () => void;
}

/**
 * Diagnostics panel of the admin UI.
 *
 * Renders the right-hand diagnostics card containing the status header
 * (success/spinner icon, status level tag, socket badge, phase display,
 * pin toggle button), the elapsed time and localized status message,
 * console controls (auto-scroll toggle, copy log, clear log), and the
 * scrollable console log list with timestamped, level-badged entries.
 *
 * @param props - The {@link DiagnosticsProps} for the component.
 * @returns The diagnostics card element.
 */
export function Diagnostics({
  t,
  isDiagnosticsPinned,
  setIsDiagnosticsPinned,
  socketDisplay,
  socketState,
  statusLevelDisplay,
  statusLevel,
  phaseDisplay,
  elapsedSec,
  localizedStatusMessage,
  parsedLogs,
  autoScrollEnabled,
  setAutoScrollEnabled,
  consoleSimpleBarRef,
  onConsoleScroll,
  onClearLog,
  onCopyLog,
  isFinished,
  wizardLocked,
  hasTrackedSessions,
  phase,
  scrollConsoleToBottom,
  collapsed,
  onToggleCollapse
}: DiagnosticsProps): React.ReactElement {
  const diagnosticsPinLabel = t(isDiagnosticsPinned ? 'unpin' : 'pin');
  const suppressPhaseStatus = wizardLocked || (hasTrackedSessions && phase === 'waiting-choice');

  return (
    <CollapsibleSection
      className={`diagnostics-section ${isDiagnosticsPinned ? 'is-sticky' : ''}`}
      title={(
        <Space>
          {isFinished
            ? <CheckCircleFilled className="section-title-icon section-title-icon-success" />
            : <SyncOutlined spin className="section-title-icon section-title-icon-sync" />}
          {t('diagnostics')}
        </Space>
      )}
      collapsed={collapsed}
      onToggle={onToggleCollapse}
      extra={(
        <Button
          className={`pin-toggle-btn ${isDiagnosticsPinned ? 'is-pinned' : ''}`}
          type="default"
          size="small"
          icon={isDiagnosticsPinned ? <PushpinFilled /> : <PushpinOutlined />}
          onClick={() => setIsDiagnosticsPinned((prev) => !prev)}
          aria-label={diagnosticsPinLabel}
          title={diagnosticsPinLabel}
        >
          {diagnosticsPinLabel}
        </Button>
      )}
    >
      <Space direction="vertical" size={10} style={{ width: '100%' }}>
        <Space style={{ width: '100%', justifyContent: 'space-between' }} wrap align="center">
          <Space wrap>
            <Tag color={statusLevel === 'error' ? 'red' : statusLevel === 'warn' ? 'orange' : 'blue'}>
              {statusLevelDisplay}
            </Tag>
            <Badge status={levelColor(socketState.toUpperCase()) as 'success' | 'processing' | 'error' | 'default' | 'warning'} text={`${t('socket')}: ${socketDisplay}`} />
            {!suppressPhaseStatus && (
              <Typography.Text type="secondary">{t('phase')}: {phaseDisplay}</Typography.Text>
            )}
          </Space>
          <Typography.Text>{t('time')}: {elapsedSec}s</Typography.Text>
        </Space>

        {!suppressPhaseStatus && (
          <Typography.Text strong>{localizedStatusMessage}</Typography.Text>
        )}

        <Space style={{ width: '100%', justifyContent: 'space-between' }} wrap>
          <Space size={8}>
            <Typography.Text>{t('autoScroll')}</Typography.Text>
            <Switch
              size="small"
              checked={autoScrollEnabled}
              onChange={(checked) => {
                setAutoScrollEnabled(checked);
                if (checked) {
                  requestAnimationFrame(scrollConsoleToBottom);
                }
              }}
              checkedChildren={t('on')}
              unCheckedChildren={t('off')}
            />
          </Space>
          <Space size={4}>
            <Button
              size="small"
              icon={<CopyOutlined />}
              onClick={onCopyLog}
            >
              {t('copyLog')}
            </Button>
            <Button
              size="small"
              danger
              icon={<DeleteOutlined />}
              onClick={onClearLog}
            >
              {t('clearLog')}
            </Button>
          </Space>
        </Space>

        <Divider className="diagnostics-separator" />

        <SimpleBar
          ref={consoleSimpleBarRef}
          style={{ maxHeight: '52vh' }}
          autoHide={false}
          scrollableNodeProps={{ onScroll: onConsoleScroll }}
        >
          <div className="console-list">
            {parsedLogs.map((entry) => (
              <div key={entry.id} className="console-row">
                <Space align="start" size={8} wrap>
                  <span className="console-timestamp" title={`${entry.localizedDate} ${entry.localizedTime}`}>
                    <span className="console-date">{entry.localizedDate}</span>
                    <span className="console-time">{entry.localizedTime}</span>
                  </span>
                  <Tag color={logBadgeColor(entry.level)}>
                    {getLogLevelDisplay(entry.level, t)}
                  </Tag>
                  {entry.terminalSeverity && (entry.terminalSeverity === 'WARN' || entry.terminalSeverity === 'ERROR' || entry.terminalSeverity === 'FATAL') && (
                    <Tag color={severityBadgeColor(entry.terminalSeverity)}>
                      {getLogLevelDisplay(entry.terminalSeverity, t)}
                    </Tag>
                  )}
                </Space>
                <Typography.Text code className="console-code">
                  {entry.message || entry.raw}
                </Typography.Text>
              </div>
            ))}
          </div>
        </SimpleBar>
      </Space>
    </CollapsibleSection>
  );
}
