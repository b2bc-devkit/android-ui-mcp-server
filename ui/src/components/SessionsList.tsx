/**
 * Active sessions list component for the admin UI.
 *
 * Renders the "active sessions" card containing per-session alerts with
 * disconnect/reconnect buttons and a quick reconnect form (IP:PORT inputs).
 * The ADB version widget lives in the card header (via `extra`).
 */

import {
  ApiOutlined,
  CloseCircleOutlined,
  CloseSquareOutlined,
  DisconnectOutlined,
  InfoCircleOutlined,
  LinkOutlined,
} from '@ant-design/icons';
import { Alert, Collapse, Descriptions, Popover, Space, Tag, Typography } from 'antd';
import type React from 'react';
import { useCallback, useMemo } from 'react';
import type { ActiveSession, AdbRuntime } from '../types.js';
import { AppButton } from './AppButton.js';
import { CollapsibleSection } from './CollapsibleSection.js';

const FULL_WIDTH_STYLE: React.CSSProperties = { width: '100%' };

/**
 * Builds a human-readable description for a single session, combining the
 * connection state, online status, serial, and endpoint.
 *
 * @param session - The active session to describe.
 * @param t - Translation function keyed by UI string key.
 * @returns The formatted description string.
 */
function formatSessionDescription(session: ActiveSession, t: (key: string) => string): string {
  const parts = [
    session.state === 'connected' ? t('sessionStateConnected') : t('sessionStatePending'),
    session.online === false ? t('sessionOnlineNo') : t('sessionOnlineYes'),
  ];

  const details = [session.serial?.trim(), session.endpoint?.trim()]
    .filter((value): value is string => Boolean(value))
    .filter((value, index, values) => values.indexOf(value) === index);

  return [...parts, ...details].join(' • ');
}

interface SessionItemProps {
  session: ActiveSession;
  t: (key: string) => string;
  sessionActionInFlight: string | null;
  onDisconnectSession: (id: string) => void;
  onReconnectSession: (id: string) => void;
  onKillSession: (id: string) => void;
  onKillAndNoReconnectSession: (id: string) => void;
}

function SessionItem({
  session,
  t,
  sessionActionInFlight,
  onDisconnectSession,
  onReconnectSession,
  onKillSession,
  onKillAndNoReconnectSession,
}: SessionItemProps): React.ReactElement {
  const disconnectKey = `disconnect:${session.id}`;
  const reconnectKey = `reconnect:${session.id}`;
  const killKey = `kill:${session.id}`;
  const killNrKey = `kill-nr:${session.id}`;
  const isWifi = session.transport === 'wifi';
  const isEmu = session.isEmulator === true;
  const transportLabel = isEmu ? t('emulator') : isWifi ? t('wifi') : t('usb');
  const transportColor = isEmu ? 'magenta' : isWifi ? 'geekblue' : 'purple';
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
    ],
    [t, session, transportLabel, sourceLabel],
  );

  const collapseItems = useMemo(
    () => [
      {
        key: 'details',
        label: (
          <Space size={4}>
            <InfoCircleOutlined />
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
    console.debug('[SessionsList] action: disconnect session: ', session.id);
    onDisconnectSession(session.id);
  }, [session.id, onDisconnectSession]);

  const onReconnectClick = useCallback(() => {
    console.debug('[SessionsList] action: reconnect session: ', session.id);
    onReconnectSession(session.id);
  }, [session.id, onReconnectSession]);

  const onKillClick = useCallback(() => {
    console.debug('[SessionsList] action: kill session: ', session.id);
    onKillSession(session.id);
  }, [session.id, onKillSession]);

  const onKillAndNoReconnectClick = useCallback(() => {
    console.debug('[SessionsList] action: kill and no reconnect session: ', session.id);
    onKillAndNoReconnectSession(session.id);
  }, [session.id, onKillAndNoReconnectSession]);

  return (
    <Alert
      key={session.id}
      showIcon
      type={
        session.online === false
          ? 'error'
          : session.state === 'connected'
            ? 'success'
            : 'info'
      }
      message={
        <Space size={8} wrap>
          <Typography.Text strong>{session.label}</Typography.Text>
          <Tag color={transportColor}>{transportLabel}</Tag>
          {sourceLabel ? (
            <Tag color={session.source === 'detected' ? 'cyan' : 'gold'}>{sourceLabel}</Tag>
          ) : null}
        </Space>
      }
      description={
        <Space direction="vertical" size={8} style={FULL_WIDTH_STYLE}>
          <Typography.Text>{descriptionText}</Typography.Text>
          <Collapse
            size="small"
            className="session-details-collapse"
            items={collapseItems}
          />
        </Space>
      }
      action={
        <Space wrap className="session-action-buttons">
          <AppButton
            size="small"
            danger
            icon={<DisconnectOutlined />}
            onClick={onDisconnectClick}
            loading={sessionActionInFlight === disconnectKey}
            disabled={sessionActionInFlight !== null}
          >
            {t('disconnect')}
          </AppButton>
          <AppButton
            size="small"
            type="primary"
            icon={<LinkOutlined />}
            onClick={onReconnectClick}
            loading={sessionActionInFlight === reconnectKey}
            disabled={sessionActionInFlight !== null}
          >
            {t('reconnect')}
          </AppButton>
          <AppButton
            size="small"
            danger
            type="primary"
            icon={<CloseCircleOutlined />}
            onClick={onKillClick}
            loading={sessionActionInFlight === killKey}
            disabled={sessionActionInFlight !== null}
          >
            {t('killSession')}
          </AppButton>
          <AppButton
            size="small"
            danger
            type="primary"
            ghost
            icon={<CloseSquareOutlined />}
            onClick={onKillAndNoReconnectClick}
            loading={sessionActionInFlight === killNrKey}
            disabled={sessionActionInFlight !== null}
          >
            {t('killAndNoReconnect')}
          </AppButton>
        </Space>
      }
    />
  );
}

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
}

/**
 * Renders the active sessions section of the admin UI.
 *
 * @param props - The {@link SessionsListProps} for the component.
 * @returns The sessions list JSX element.
 */
export function SessionsList({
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
}: SessionsListProps): React.ReactElement {
  const adbDetailsItems = useMemo(
    () =>
      adbRuntime
        ? [
            { key: 'version', label: t('adbVersion'), children: adbRuntime.version || '—' },
            { key: 'path', label: t('adbPath'), children: adbRuntime.path || '—' },
            {
              key: 'pid',
              label: t('adbPid'),
              children: adbRuntime.pid != null ? String(adbRuntime.pid) : '—',
            },
            { key: 'host', label: t('adbHost'), children: adbRuntime.host || '—' },
            {
              key: 'port',
              label: t('adbPort'),
              children: adbRuntime.port != null ? String(adbRuntime.port) : '—',
            },
          ]
        : [],
    [t, adbRuntime],
  );

  return (
    <CollapsibleSection
      className="stacked-section"
      title={
        <Space>
          <ApiOutlined className="section-title-icon section-title-icon-sessions" />
          {t('activeSessions')}
        </Space>
      }
      collapsed={collapsed}
      onToggle={onToggleCollapse}
      extra={
        <Popover
          trigger="hover"
          placement="bottomLeft"
          title={t('adbDetails')}
          content={
            adbRuntime?.installed ? (
              <Descriptions
                size="small"
                column={1}
                className="adb-details-descriptions"
                items={adbDetailsItems}
              />
            ) : (
              <Typography.Text type="secondary">
                {adbRuntime?.message || t('adbMissing')}
              </Typography.Text>
            )
          }
        >
          <span
            className={`adb-version-widget ${adbRuntime?.installed ? 'ok' : 'missing'}`}
            title={adbWidgetTitle}
          >
            {adbWidgetText}
            <InfoCircleOutlined className="adb-info-icon" />
          </span>
        </Popover>
      }
      t={t}
    >
      <Space direction="vertical" size={10} style={FULL_WIDTH_STYLE}>
        {activeSessions.length === 0 && (
          <Typography.Text type="secondary">{t('noActiveSessions')}</Typography.Text>
        )}
        {activeSessions.map((session) => (
          <SessionItem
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

        {activeSessions.length === 0 && null}
      </Space>
    </CollapsibleSection>
  );
}
