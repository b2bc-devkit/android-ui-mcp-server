/**
 * `SessionRow` — a single dense row in the active-sessions list, composed
 * from the shared {@link ListRow} / {@link StatusDot} / {@link IconButton} /
 * {@link MoreActionsButton} primitives.
 *
 * Row layout: transport icon, label + status dot + transport/source tags,
 * description subtitle, then right-aligned actions (reconnect, disconnect,
 * kebab menu with kill / kill-without-reconnect). An expandable details
 * {@link Collapse} panel sits below the row.
 */
import { Collapse, Descriptions, Space, Tag } from 'antd';
import { formatScrcpyStatus } from '../utils/scrcpy.js';
import { formatUiAutomatorStatus } from '../utils/uiAutomator.js';
import type { MenuProps } from 'antd';
import type React from 'react';
import { useCallback, useMemo } from 'react';
import type { ActiveSession } from '../types.js';
import { formatSessionDescription } from '../utils/sessionHelpers.js';
import { Codicon, IconButton, ListRow, MoreActionsButton, StatusDot } from './ui/index.js';

/**
 * Props for the {@link SessionRow} component.
 */
export interface SessionRowProps {
  /** The session to render. */
  session: ActiveSession;
  /** Translation function for the active locale. */
  t: (key: string) => string;
  /** In-flight session action key (`disconnect:<id>` / …), or null when idle. */
  sessionActionInFlight: string | null;
  /** Disconnect the session (device stays paired). */
  onDisconnectSession: (id: string) => void;
  /** Reconnect a dropped session. */
  onReconnectSession: (id: string) => void;
  /** Kill the session's device connection. */
  onKillSession: (id: string) => void;
  /** Kill the session and disable auto-reconnect. */
  onKillAndNoReconnectSession: (id: string) => void;
}

/**
 * Renders one session row with an expandable details panel.
 *
 * @param props - The {@link SessionRowProps} for the component.
 * @returns The row element.
 */
export function SessionRow({
  session,
  t,
  sessionActionInFlight,
  onDisconnectSession,
  onReconnectSession,
  onKillSession,
  onKillAndNoReconnectSession,
}: SessionRowProps): React.ReactElement {
  const disconnectKey = `disconnect:${session.id}`;
  const reconnectKey = `reconnect:${session.id}`;
  const killKey = `kill:${session.id}`;
  const killNrKey = `kill-nr:${session.id}`;
  const isWifi = session.transport === 'wifi';
  const isEmu = session.isEmulator === true;
  const transportLabel = isEmu ? t('emulator') : isWifi ? t('wifi') : t('usb');
  // Themed tag tints: geekblue → blue, purple → purple, cyan → teal, so
  // USB/emulator/WiFi badges read as three distinct hues.
  const transportColor = isEmu ? 'purple' : isWifi ? 'cyan' : 'geekblue';
  const transportTagIcon = isEmu ? 'robot' : isWifi ? 'radio-tower' : 'plug';
  const sourceColor = session.source === 'detected' ? 'green' : 'gold';
  const sourceIcon = session.source === 'detected' ? 'search' : 'wand';
  const sourceLabel =
    session.source === 'detected'
      ? t('sessionSourceDetected')
      : session.source === 'wizard'
        ? t('sessionSourceWizard')
        : null;

  const descriptionText = useMemo(
    () => formatSessionDescription(session, t),
    [session, t],
  );

  const sessionDetailsItems = useMemo(
    () => [
      { key: 'id', label: t('sessionDetailId'), children: session.id },
      { key: 'transport', label: t('sessionDetailTransport'), children: transportLabel },
      {
        key: 'state',
        label: t('sessionDetailState'),
        children:
          session.state === 'connected' ? t('sessionStateConnected') : t('sessionStatePending'),
      },
      { key: 'source', label: t('sessionDetailSource'), children: sourceLabel || '—' },
      { key: 'serial', label: t('sessionDetailSerial'), children: session.serial || '—' },
      {
        key: 'endpoint',
        label: t('sessionDetailEndpoint'),
        children: session.endpoint || '—',
      },
      { key: 'model', label: t('sessionDetailModel'), children: session.model || '—' },
      {
        key: 'product',
        label: t('sessionDetailProduct'),
        children: session.product || '—',
      },
      { key: 'device', label: t('sessionDetailDevice'), children: session.device || '—' },
      {
        key: 'online',
        label: t('sessionDetailOnline'),
        children: session.online === false ? t('sessionOnlineNo') : t('sessionOnlineYes'),
      },
      {
        key: 'adbPath',
        label: t('sessionDetailAdbPath'),
        children: session.adbPath || '—',
      },
      {
        key: 'uiAutomator',
        label: t('sessionDetailUiAutomator'),
        children: session.uiAutomator ? formatUiAutomatorStatus(t, session.uiAutomator) : '—',
      },
      {
        key: 'scrcpy',
        label: t('scrcpy'),
        children: session.scrcpy
          ? `${t('livePreviewConnected')} • ${formatScrcpyStatus(session.scrcpy)}`
          : '—',
      },
    ],
    [t, session, transportLabel, sourceLabel],
  );

  const collapseItems = useMemo(
    () => [
      {
        key: 'details',
        label: (
          <Space size={4}>
            <Codicon name="info" />
            {t('sessionDetails')}
          </Space>
        ),
        children: (
          <Descriptions
            size="small"
            column={1}
            className="session-details-descriptions"
            items={sessionDetailsItems}
          />
        ),
      },
    ],
    [t, sessionDetailsItems],
  );

  const onDisconnectClick = useCallback(() => {
    console.debug('[SessionRow] action: disconnect session: ', session.id);
    onDisconnectSession(session.id);
  }, [session.id, onDisconnectSession]);

  const onReconnectClick = useCallback(() => {
    console.debug('[SessionRow] action: reconnect session: ', session.id);
    onReconnectSession(session.id);
  }, [session.id, onReconnectSession]);

  const onKillClick = useCallback(() => {
    console.debug('[SessionRow] action: kill session: ', session.id);
    onKillSession(session.id);
  }, [session.id, onKillSession]);

  const onKillAndNoReconnectClick = useCallback(() => {
    console.debug('[SessionRow] action: kill and no reconnect session: ', session.id);
    onKillAndNoReconnectSession(session.id);
  }, [session.id, onKillAndNoReconnectSession]);

  const menuItems = useMemo<NonNullable<MenuProps['items']>>(
    () => [
      {
        key: 'kill',
        label: t('killSession'),
        icon: <Codicon name="error" />,
        danger: true,
      },
      {
        key: 'kill-nr',
        label: t('killAndNoReconnect'),
        icon: <Codicon name="chrome-close" />,
        danger: true,
      },
    ],
    [t],
  );

  const onMenuClick = useCallback<NonNullable<MenuProps['onClick']>>(
    ({ key }) => {
      if (key === 'kill') onKillClick();
      else if (key === 'kill-nr') onKillAndNoReconnectClick();
    },
    [onKillClick, onKillAndNoReconnectClick],
  );

  const transportIcon = isEmu ? 'device-mobile' : isWifi ? 'radio-tower' : 'device-desktop';
  const busy = sessionActionInFlight !== null;

  return (
    <div className="session-row-wrap">
      <ListRow
        className="session-row"
        icon={<Codicon name={transportIcon} />}
        title={
          <>
            {session.label}
            <StatusDot
              status={session.online !== false && session.state === 'connected' ? 'on' : 'off'}
            />
            <Tag color={transportColor} icon={<Codicon name={transportTagIcon} />}>
              {transportLabel}
            </Tag>
            {sourceLabel ? (
              <Tag color={sourceColor} icon={<Codicon name={sourceIcon} />}>
                {sourceLabel}
              </Tag>
            ) : null}
          </>
        }
        subtitle={descriptionText}
        actions={
          <>
            <IconButton
              tone="accent"
              icon={<Codicon name="link" />}
              onClick={onReconnectClick}
              loading={sessionActionInFlight === reconnectKey}
              disabled={busy}
              title={t('reconnect')}
            />
            <IconButton
              tone="danger"
              icon={<Codicon name="debug-disconnect" />}
              onClick={onDisconnectClick}
              loading={sessionActionInFlight === disconnectKey}
              disabled={busy}
              title={t('disconnect')}
            />
            <MoreActionsButton
              items={menuItems}
              onMenuClick={onMenuClick}
              disabled={busy}
              loading={
                sessionActionInFlight === killKey || sessionActionInFlight === killNrKey
              }
            />
          </>
        }
      />
      <Collapse
        size="small"
        className="session-details-collapse"
        items={collapseItems}
      />
    </div>
  );
}
