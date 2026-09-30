/**
 * `DiagnosticsStatusBar` — the one-line status strip at the top of the
 * Diagnostics (Logcat) tool window: status-level tag, IPC channel badge,
 * current phase, elapsed time, and the localized status message.
 */

import { ClockCircleOutlined } from '@ant-design/icons';
import { Badge, Tag, Typography } from 'antd';
import type React from 'react';
import { memo } from 'react';
import { useElapsedSeconds } from '../hooks/useElapsedSeconds.js';
import type { SetupStatusLevel } from '../types.js';
import { levelColor } from '../utils/phaseHelpers.js';

/**
 * Props for the {@link DiagnosticsStatusBar} component.
 */
export interface DiagnosticsStatusBarProps {
  /** Translation function for the active locale. */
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
  /** Server-reported elapsed setup time (ms); ticked locally once per second. */
  elapsedMs: number;
  /** Localized current status message. */
  localizedStatusMessage: string;
  /** Whether phase/status output should be suppressed (idle steady-state). */
  suppressPhaseStatus: boolean;
}

/**
 * `ElapsedTime` — the ticking "Time: Ns" label. The 1s tick is isolated to
 * this leaf so it does not re-render the whole status bar or app.
 */
const ElapsedTime = memo(({
  t,
  elapsedMs,
}: {
  t: (key: string) => string;
  elapsedMs: number;
}): React.ReactElement => {
  const elapsedSec = useElapsedSeconds(elapsedMs);
  return (
    <Typography.Text type="secondary" className="diagnostics-elapsed">
      <ClockCircleOutlined /> {t('time')}: {elapsedSec}s
    </Typography.Text>
  );
});

/**
 * Renders the diagnostics status strip.
 *
 * @param props - The {@link DiagnosticsStatusBarProps} for the component.
 * @returns The status bar element.
 */
export function DiagnosticsStatusBar({
  t,
  channelDisplay,
  channelState,
  statusLevelDisplay,
  statusLevel,
  phaseDisplay,
  elapsedMs,
  localizedStatusMessage,
  suppressPhaseStatus,
}: DiagnosticsStatusBarProps): React.ReactElement {
  return (
    <div className="diagnostics-statusbar">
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
      <ElapsedTime t={t} elapsedMs={elapsedMs} />
      {!suppressPhaseStatus && (
        <Typography.Text className="diagnostics-status-message">
          {localizedStatusMessage}
        </Typography.Text>
      )}
    </div>
  );
}
