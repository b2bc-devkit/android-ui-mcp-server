/**
 * Active sessions list component for the admin UI.
 *
 * Renders the "Connected Devices" tool window containing one dense
 * {@link SessionRow} per session plus the {@link AdbInfoPopover} widget in
 * the section header.
 */

import { ApiOutlined } from '@ant-design/icons';
import type React from 'react';
import { memo } from 'react';
import type { ActiveSession, AdbRuntime } from '../types.js';
import { AdbInfoPopover } from './AdbInfoPopover.js';
import { ScrcpyPopover } from './ScrcpyPopover.js';
import { SessionRow } from './SessionRow.js';
import { UiAutomatorPopover } from './UiAutomatorPopover.js';
import { CollapsibleSection, EmptyText, SectionTitle } from './ui/index.js';

/**
 * Props for the {@link SessionsList} component.
 */
export interface SessionsListProps {
  /** Translation function for the active locale. */
  t: (key: string) => string;
  /** List of active ADB sessions. */
  activeSessions: ActiveSession[];
  /** In-flight session action key, or null when idle. */
  sessionActionInFlight: string | null;
  /** Callback invoked when the user clicks "disconnect" for a session. */
  onDisconnectSession: (id: string) => void;
  /** Callback invoked when the user clicks "reconnect" for a session. */
  onReconnectSession: (id: string) => void;
  /** Callback invoked when the user clicks "kill" for a session. */
  onKillSession: (id: string) => void;
  /** Callback invoked when the user clicks "kill and don't reconnect" for a session. */
  onKillAndNoReconnectSession: (id: string) => void;
  /** Whether the section body is currently collapsed. */
  collapsed: boolean;
  /** Callback invoked when the user clicks the collapse/expand toggle. */
  onToggleCollapse: () => void;
  /** ADB runtime info (installed status, version, message). */
  adbRuntime: AdbRuntime | null;
  /** Title (tooltip) text for the ADB version widget. */
  adbWidgetTitle: string;
  /** Visible text for the ADB version widget. */
  adbWidgetText: string;
  /** Whether the persistent UiAutomator2 server feature is enabled. */
  uiAutomatorEnabled: boolean;
}

/**
 * Renders the active sessions section of the admin UI.
 *
 * @param props - The {@link SessionsListProps} for the component.
 * @returns The sessions list JSX element.
 */
export const SessionsList = memo(({
  t,
  activeSessions,
  sessionActionInFlight,
  onDisconnectSession,
  onReconnectSession,
  onKillSession,
  onKillAndNoReconnectSession,
  collapsed,
  onToggleCollapse,
  adbRuntime,
  adbWidgetTitle,
  adbWidgetText,
  uiAutomatorEnabled,
}: SessionsListProps): React.ReactElement => {
  return (
    <CollapsibleSection
      className="stacked-section"
      title={
        <SectionTitle icon={<ApiOutlined />} iconTone="sessions">
          {t('activeSessions')}
        </SectionTitle>
      }
      collapsed={collapsed}
      onToggle={onToggleCollapse}
      extra={
        <span className="sessions-header-widgets">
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
        </span>
      }
      t={t}
    >
      <div className="session-list">
        {activeSessions.length === 0 && <EmptyText>{t('noActiveSessions')}</EmptyText>}
        {activeSessions.map((session) => (
          <SessionRow
            key={session.id}
            session={session}
            t={t}
            sessionActionInFlight={sessionActionInFlight}
            onDisconnectSession={onDisconnectSession}
            onReconnectSession={onReconnectSession}
            onKillSession={onKillSession}
            onKillAndNoReconnectSession={onKillAndNoReconnectSession}
          />
        ))}
      </div>
    </CollapsibleSection>
  );
});
