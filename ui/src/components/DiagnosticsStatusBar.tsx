/**
 * `DiagnosticsStatusBar` — the one-line status strip at the top of the
 * Diagnostics tool window, shown only while a setup/pairing operation is
 * actually in progress (or in a warn/error state): status-level tag,
 * current phase and the localized status message. In steady state the
 * strip is suppressed entirely — IPC state and uptime are permanent
 * residents of the window's bottom status bar instead.
 */
import { Tag, Typography } from 'antd';
import type React from 'react';
import type { SetupStatusLevel } from '../types.js';

/**
 * Props for the {@link DiagnosticsStatusBar} component.
 */
export interface DiagnosticsStatusBarProps {
  /** Translation function for the active locale. */
  t: (key: string) => string;
  /** Human-readable status level label for display. */
  statusLevelDisplay: string;
  /** Raw status level used for the status tag color. */
  statusLevel: SetupStatusLevel;
  /** Human-readable current setup phase label. */
  phaseDisplay: string;
  /** Localized current status message. */
  localizedStatusMessage: string;
}

/**
 * Renders the diagnostics status strip.
 *
 * @param props - The {@link DiagnosticsStatusBarProps} for the component.
 * @returns The status bar element.
 */
export function DiagnosticsStatusBar({
  t,
  statusLevelDisplay,
  statusLevel,
  phaseDisplay,
  localizedStatusMessage,
}: DiagnosticsStatusBarProps): React.ReactElement {
  return (
    <div className="diagnostics-statusbar">
      <Tag
        color={statusLevel === 'error' ? 'red' : statusLevel === 'warn' ? 'orange' : 'blue'}
      >
        {statusLevelDisplay}
      </Tag>
      <Typography.Text type="secondary">
        {t('phase')}: {phaseDisplay}
      </Typography.Text>
      <Typography.Text className="diagnostics-status-message">
        {localizedStatusMessage}
      </Typography.Text>
    </div>
  );
}
