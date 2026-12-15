/**
 * `StatusBar` — the slim bottom status strip of the window, holding the
 * global telemetry that used to crowd the panel headers: ADB / UiAutomator /
 * scrcpy aggregate widgets on the left, and the IPC channel state, uptime
 * counter and app version (with the updater popover) on the right.
 */
import type React from 'react';
import { memo } from 'react';
import { useElapsedSeconds } from '../hooks/useElapsedSeconds.js';
import type { ActiveSession, AdbRuntime, AppUpdateStatus, ChannelState } from '../types.js';
import { formatUptime } from '../utils/formatHelpers.js';
import { AdbInfoPopover } from './AdbInfoPopover.js';
import { ScrcpyPopover } from './ScrcpyPopover.js';
import { UiAutomatorPopover } from './UiAutomatorPopover.js';
import { UpdateControl } from './UpdateControl.js';

/** Props for the {@link StatusBar} component. */
export interface StatusBarProps {
  /** Translation function for the active locale. */
  t: (key: string) => string;
  /** List of active ADB sessions. */
  activeSessions: ActiveSession[];
  /** ADB runtime info (installed status, version, message). */
  adbRuntime: AdbRuntime | null;
  /** Title (tooltip) text for the ADB version widget. */
  adbWidgetTitle: string;
  /** Visible text for the ADB version widget. */
  adbWidgetText: string;
  /** Whether the persistent UiAutomator2 server feature is enabled. */
  uiAutomatorEnabled: boolean;
  /** Native IPC channel state. */
  channelState: ChannelState;
  /** Human-readable channel connection state for display. */
  channelDisplay: string;
  /** Server-reported elapsed setup time (ms); ticked locally once per second. */
  elapsedMs: number;
  /** Latest updater status (`undefined` while first loading). */
  appUpdateStatus: AppUpdateStatus | undefined;
  /** Start an update check. */
  onCheckUpdate: () => void;
  /** Retry installation of an already discovered update. */
  onInstallUpdate: () => void;
  /** Restart into the installed update. */
  onRestartUpdate: () => void;
  /** Quit the app and remove the package-manager installation entirely. */
  onUninstall: () => void;
}

/**
 * Ticking uptime label — the 1s tick is isolated to this leaf so it does
 * not re-render the whole status bar.
 */
const UptimeTick = memo(({
  t,
  elapsedMs,
}: {
  t: (key: string) => string;
  elapsedMs: number;
}): React.ReactElement => {
  const elapsedSec = useElapsedSeconds(elapsedMs);
  return (
    <span
      className="statusbar-item statusbar-uptime"
      title={`${elapsedSec}s`}
      data-testid="statusbar-uptime"
    >
      {t('statusBarUptime')}: {formatUptime(elapsedSec * 1000)}
    </span>
  );
});

/**
 * Renders the bottom status bar.
 *
 * @param props - The {@link StatusBarProps} for the component.
 * @returns The status bar element.
 */
export const StatusBar = memo(({
  t,
  activeSessions,
  adbRuntime,
  adbWidgetTitle,
  adbWidgetText,
  uiAutomatorEnabled,
  channelState,
  channelDisplay,
  elapsedMs,
  appUpdateStatus,
  onCheckUpdate,
  onInstallUpdate,
  onRestartUpdate,
  onUninstall,
}: StatusBarProps): React.ReactElement => {
  const ipcOk = channelState === 'connected';
  return (
    <footer className="statusbar" data-testid="statusbar">
      <div className="statusbar-left">
        <AdbInfoPopover
          t={t}
          adbRuntime={adbRuntime}
          widgetTitle={adbWidgetTitle}
          widgetText={adbWidgetText}
        />
        <UiAutomatorPopover
          t={t}
          activeSessions={activeSessions}
          uiAutomatorEnabled={uiAutomatorEnabled}
        />
        <ScrcpyPopover t={t} activeSessions={activeSessions} />
      </div>
      <div className="statusbar-right">
        <span
          className={`statusbar-item statusbar-ipc ${ipcOk ? 'ok' : 'error'}`}
          data-testid="statusbar-ipc"
        >
          <span className="statusbar-dot" />
          IPC: {channelDisplay}
        </span>
        <UptimeTick t={t} elapsedMs={elapsedMs} />
        <span className="statusbar-item statusbar-version">
          <UpdateControl
            t={t}
            status={appUpdateStatus}
            onCheck={onCheckUpdate}
            onInstall={onInstallUpdate}
            onRestart={onRestartUpdate}
            onUninstall={onUninstall}
          />
        </span>
      </div>
    </footer>
  );
});
