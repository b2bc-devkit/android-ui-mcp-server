/**
 * Quick WiFi reconnect section — a collapsible card with IP:PORT inputs for
 * reconnecting to a previously paired WiFi device when its ADB port changed.
 *
 * Only rendered when at least one active WiFi session exists (i.e. the device
 * was paired via WiFi before). When no WiFi session is present, the section is
 * hidden entirely.
 */

import { LinkOutlined, WifiOutlined } from '@ant-design/icons';
import { Col, Input, Row, Space, Typography } from 'antd';
import type React from 'react';
import { useCallback } from 'react';
import { AppButton } from './AppButton.js';
import { CollapsibleSection } from './CollapsibleSection.js';

const FULL_WIDTH_STYLE: React.CSSProperties = { width: '100%' };
const ROW_GUTTER: [number, number] = [10, 10];

export interface WifiQuickConnectSectionProps {
  /** Translation function for the active locale. */
  t: (key: string) => string;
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
  /** In-flight session action key, or null when idle. */
  sessionActionInFlight: string | null;
  /** Whether the section body is currently collapsed. */
  collapsed: boolean;
  /** Callback invoked when the user clicks the collapse/expand toggle. */
  onToggleCollapse: () => void;
}

/**
 * Renders the quick WiFi reconnect section.
 *
 * @param props - The {@link WifiQuickConnectSectionProps} for the component.
 * @returns The WiFi quick reconnect section JSX element.
 */
export function WifiQuickConnectSection({
  t,
  quickConnectIp,
  setQuickConnectIp,
  quickConnectPort,
  setQuickConnectPort,
  onQuickReconnectEndpoint,
  sessionActionInFlight,
  collapsed,
  onToggleCollapse,
}: WifiQuickConnectSectionProps): React.ReactElement {
  const onIpChange = useCallback(
    (e: React.ChangeEvent<HTMLInputElement>) => setQuickConnectIp(e.target.value),
    [setQuickConnectIp],
  );
  const onPortChange = useCallback(
    (e: React.ChangeEvent<HTMLInputElement>) => setQuickConnectPort(e.target.value),
    [setQuickConnectPort],
  );

  return (
    <CollapsibleSection
      className="stacked-section"
      title={
        <Space>
          <WifiOutlined className="section-title-icon section-title-icon-wifi-quick" />
          {t('wifiQuickConnectSection')}
        </Space>
      }
      collapsed={collapsed}
      onToggle={onToggleCollapse}
      t={t}
    >
      <Space direction="vertical" size={10} style={FULL_WIDTH_STYLE}>
        <Typography.Text type="secondary">{t('wifiQuickConnectSectionHint')}</Typography.Text>
        <Row gutter={ROW_GUTTER}>
          <Col xs={24} md={12}>
            <Input
              value={quickConnectIp}
              onChange={onIpChange}
              placeholder={t('connectIpPlaceholder')}
            />
          </Col>
          <Col xs={24} md={12}>
            <Input
              value={quickConnectPort}
              onChange={onPortChange}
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
      </Space>
    </CollapsibleSection>
  );
}
