/**
 * `SessionRow` — a single dense row in the active-sessions list.
 *
 * Visual hierarchy per the design audit: the status dot plus the device
 * label carry the primary meaning; the endpoint sits underneath in dim
 * monospace. The transport is a small monochrome glyph on the right instead
 * of a colored tag, and all actions collapse into a preview button plus a
 * kebab menu that surface on hover. A session mirrored in the Live Preview
 * gets an accent edge so the eye links the row to the stream.
 */
import { Collapse, Descriptions, Space } from 'antd';
import { formatScrcpyStatus } from '../utils/scrcpy.js';
import { formatUiAutomatorStatus } from '../utils/uiAutomator.js';
import type { MenuProps } from 'antd';
import type React from 'react';
import { useCallback, useMemo } from 'react';
import type { ActiveSession } from '../types.js';
import { Codicon, IconButton, ListRow, MoreActionsButton, StatusDot } from './ui/index.js';

/** Expand icon for the session-details Collapse. */
function renderSessionExpandIcon({ isActive }: { isActive?: boolean }) {
  return <Codicon name={isActive ? 'chevron-down' : 'chevron-right'} />;
}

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
  /** Whether this session is currently mirrored in the Live Preview. */
  previewing: boolean;
  /** Disconnect the session (device stays paired). */
  onDisconnectSession: (id: string) => void;
  /** Reconnect a dropped session. */
  onReconnectSession: (id: string) => void;
  /** Kill the session's device connection. */
  onKillSession: (id: string) => void;
  /** Kill the session and disable auto-reconnect. */
  onKillAndNoReconnectSession: (id: string) => void;
  /** Open the session's device in the Live Preview. */
  onPreviewSession: (serial: string) => void;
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
  previewing,
  onDisconnectSession,
  onReconnectSession,
  onKillSession,
  onKillAndNoReconnectSession,
  onPreviewSession,
}: SessionRowProps): React.ReactElement {
  const disconnectKey = `disconnect:${session.id}`;
  const reconnectKey = `reconnect:${session.id}`;
  const killKey = `kill:${session.id}`;
  const killNrKey = `kill-nr:${session.id}`;
  const isWifi = session.transport === 'wifi';
  const isEmu = session.isEmulator === true;
  const transportLabel = isEmu ? t('emulator') : isWifi ? t('wifi') : t('usb');
  const transportGlyph = isEmu ? 'robot' : isWifi ? 'radio-tower' : 'plug';
  const sourceLabel =
    session.source === 'detected'
      ? t('sessionSourceDetected')
      : session.source === 'wizard'
        ? t('sessionSourceWizard')
        : null;

  // Subtitle: just the addressing facts in monospace — connectivity state is
  // already carried by the status dot, so repeating "connected • online" as
  // text would be noise.
  const subtitleText = useMemo(() => {
    const details = [session.endpoint?.trim(), session.serial?.trim()]
      .filter((value): value is string => Boolean(value))
      .filter((value, index, values) => values.indexOf(value) === index);
    return details.join(' • ');
  }, [session.endpoint, session.serial]);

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

  const onPreviewClick = useCallback(() => {
    console.debug('[SessionRow] action: preview session: ', session.serial);
    if (session.serial) onPreviewSession(session.serial);
  }, [session.serial, onPreviewSession]);

  const menuItems = useMemo<NonNullable<MenuProps['items']>>(
    () => [
      {
        key: 'reconnect',
        label: t('reconnect'),
        icon: <Codicon name="link" />,
      },
      {
        key: 'disconnect',
        label: t('disconnect'),
        icon: <Codicon name="debug-disconnect" />,
      },
      { type: 'divider' },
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
      if (key === 'reconnect') onReconnectClick();
      else if (key === 'disconnect') onDisconnectClick();
      else if (key === 'kill') onKillClick();
      else if (key === 'kill-nr') onKillAndNoReconnectClick();
    },
    [onReconnectClick, onDisconnectClick, onKillClick, onKillAndNoReconnectClick],
  );

  const busy = sessionActionInFlight !== null;
  const busyAny =
    sessionActionInFlight === reconnectKey ||
    sessionActionInFlight === disconnectKey ||
    sessionActionInFlight === killKey ||
    sessionActionInFlight === killNrKey;

  return (
    <div className={`session-row-wrap${previewing ? ' is-previewing' : ''}`}>
      <ListRow
        className="session-row"
        icon={
          <StatusDot
            status={session.online !== false && session.state === 'connected' ? 'on' : 'off'}
          />
        }
        title={<span className="session-row-label">{session.label}</span>}
        subtitle={
          subtitleText ? <span className="session-row-endpoint">{subtitleText}</span> : null
        }
        actions={
          <>
            <Codicon name={transportGlyph} className="session-row-transport" />
            {session.serial ? (
              <IconButton
                tone={previewing ? 'accent' : 'default'}
                icon={<Codicon name="device-camera-video" />}
                onClick={onPreviewClick}
                title={t('livePreviewTitle')}
                className="session-row-hover-action"
              />
            ) : null}
            <MoreActionsButton
              items={menuItems}
              onMenuClick={onMenuClick}
              disabled={busy}
              loading={busyAny}
              className="session-row-hover-action"
            />
          </>
        }
      />
      <Collapse
        size="small"
        className="session-details-collapse"
        expandIcon={renderSessionExpandIcon}
        items={collapseItems}
      />
    </div>
  );
}
