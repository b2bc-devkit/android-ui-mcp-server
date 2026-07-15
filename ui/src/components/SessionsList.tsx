/**
 * Active sessions list component for the admin UI.
 *
 * Renders the "active sessions" card containing per-session alerts with
 * disconnect/reconnect buttons and a quick reconnect form (IP:PORT inputs).
 */

import {
  ApiOutlined,
  CloseCircleOutlined,
  CloseSquareOutlined,
  DisconnectOutlined,
  InfoCircleOutlined,
  LinkOutlined,
} from '@ant-design/icons';
import {
  Alert,
  Col,
  Collapse,
  Descriptions,
  Divider,
  Input,
  Row,
  Space,
  Tag,
  Typography,
} from 'antd';
import type React from 'react';
import { useCallback } from 'react';
import type { ActiveSession } from '../types.js';
import { AppButton } from './AppButton.js';
import { CollapsibleSection } from './CollapsibleSection.js';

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
  /** Quick reconnect IP input value. */
  quickConnectIp: string;
  /** Setter for the quick reconnect IP input. */
  setQuickConnectIp: React.Dispatch<React.SetStateAction<string>>;
  /** Quick reconnect port input value. */
  quickConnectPort: string;
  /** Setter for the quick reconnect port input. */
  setQuickConnectPort: React.Dispatch<React.SetStateAction<string>>;
  /** Callback invoked when the user submits the quick reconnect form. */
  onQuickReconnectEndpoint: () => void;
  /** Whether the section body is currently collapsed. */
  collapsed: boolean;
  /** Callback invoked when the user clicks the collapse/expand toggle. */
  onToggleCollapse: () => void;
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
  quickConnectIp,
  setQuickConnectIp,
  quickConnectPort,
  setQuickConnectPort,
  onQuickReconnectEndpoint,
  collapsed,
  onToggleCollapse,
}: SessionsListProps): React.ReactElement {
  /**
   * Builds a human-readable description for a single session, combining the
   * connection state, online status, serial, and endpoint.
   *
   * @param session - The active session to describe.
   * @returns The formatted description string.
   */
  const formatSessionDescription = (session: ActiveSession): string => {
    const parts = [
      session.state === 'connected' ? t('sessionStateConnected') : t('sessionStatePending'),
      session.online === false ? t('sessionOnlineNo') : t('sessionOnlineYes'),
    ];

    const details = [session.serial?.trim(), session.endpoint?.trim()]
      .filter((value): value is string => Boolean(value))
      .filter((value, index, values) => values.indexOf(value) === index);

    return [...parts, ...details].join(' • ');
  };

  const onQuickConnectIpChange = useCallback(
    (event: React.ChangeEvent<HTMLInputElement>) => setQuickConnectIp(event.target.value),
    [setQuickConnectIp],
  );

  const onQuickConnectPortChange = useCallback(
    (event: React.ChangeEvent<HTMLInputElement>) => setQuickConnectPort(event.target.value),
    [setQuickConnectPort],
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
      t={t}
    >
      <Space direction="vertical" size={10} style={{ width: '100%' }}>
        {activeSessions.length === 0 && (
          <Typography.Text type="secondary">{t('noActiveSessions')}</Typography.Text>
        )}
        {/* biome-ignore lint/complexity/noExcessiveCognitiveComplexity: session card renderer with per-session action buttons and status badges */}
        {activeSessions.map((session) => {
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

          const sessionDetails = (
            <Descriptions
              size="small"
              column={1}
              bordered
              className="session-details-descriptions"
              items={[
                { key: 'id', label: t('sessionDetailId'), children: session.id },
                { key: 'transport', label: t('sessionDetailTransport'), children: transportLabel },
                {
                  key: 'state',
                  label: t('sessionDetailState'),
                  children:
                    session.state === 'connected'
                      ? t('sessionStateConnected')
                      : t('sessionStatePending'),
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
              ]}
            />
          );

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
                <Space direction="vertical" size={8} style={{ width: '100%' }}>
                  <Typography.Text>{formatSessionDescription(session)}</Typography.Text>
                  <Collapse
                    size="small"
                    className="session-details-collapse"
                    items={[
                      {
                        key: 'details',
                        label: (
                          <Space size={4}>
                            <InfoCircleOutlined />
                            {t('sessionDetails')}
                          </Space>
                        ),
                        children: sessionDetails,
                      },
                    ]}
                  />
                </Space>
              }
              action={
                <Space wrap className="session-action-buttons">
                  <AppButton
                    size="small"
                    danger
                    icon={<DisconnectOutlined />}
                    // biome-ignore lint/performance/noJsxPropsBind: handler depends on loop variable session.id
                    onClick={() => onDisconnectSession(session.id)}
                    loading={sessionActionInFlight === disconnectKey}
                    disabled={sessionActionInFlight !== null}
                  >
                    {t('disconnect')}
                  </AppButton>
                  <AppButton
                    size="small"
                    type="primary"
                    icon={<LinkOutlined />}
                    // biome-ignore lint/performance/noJsxPropsBind: handler depends on loop variable session.id
                    onClick={() => onReconnectSession(session.id)}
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
                    // biome-ignore lint/performance/noJsxPropsBind: handler depends on loop variable session.id
                    onClick={() => onKillSession(session.id)}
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
                    // biome-ignore lint/performance/noJsxPropsBind: handler depends on loop variable session.id
                    onClick={() => onKillAndNoReconnectSession(session.id)}
                    loading={sessionActionInFlight === killNrKey}
                    disabled={sessionActionInFlight !== null}
                  >
                    {t('killAndNoReconnect')}
                  </AppButton>
                </Space>
              }
            />
          );
        })}

        {activeSessions.length === 0 && (
          <>
            <Divider style={{ margin: '6px 0' }} />
            <Typography.Text strong>{t('quickReconnectTitle')}</Typography.Text>
            <Typography.Text type="secondary">{t('quickReconnectHint')}</Typography.Text>
            <Row gutter={[10, 10]}>
              <Col xs={24} md={12}>
                <Input
                  value={quickConnectIp}
                  onChange={onQuickConnectIpChange}
                  placeholder={t('connectIpPlaceholder')}
                />
              </Col>
              <Col xs={24} md={12}>
                <Input
                  value={quickConnectPort}
                  onChange={onQuickConnectPortChange}
                  placeholder={t('connectPortPlaceholder')}
                />
              </Col>
            </Row>
            <AppButton
              type="primary"
              icon={<LinkOutlined />}
              onClick={onQuickReconnectEndpoint}
              loading={sessionActionInFlight === 'quick-reconnect-endpoint'}
              disabled={sessionActionInFlight !== null}
            >
              {t('quickReconnectButton')}
            </AppButton>
          </>
        )}
      </Space>
    </CollapsibleSection>
  );
}
