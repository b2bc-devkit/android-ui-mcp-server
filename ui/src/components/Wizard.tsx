import { KeyOutlined, LinkOutlined, UsbOutlined, WifiOutlined } from '@ant-design/icons';
import {
  Alert,
  Card,
  Col,
  Divider,
  Input,
  Radio,
  Row,
  Space,
  Spin,
  Steps,
  Tag,
  Typography,
} from 'antd';
import type React from 'react';
import { useCallback } from 'react';
import SimpleBar from 'simplebar-react';
import type { Snapshot } from '../types.js';
import { AppButton } from './AppButton.js';
import { CollapsibleSection } from './CollapsibleSection.js';

/**
 * Props for the {@link Wizard} component.
 */
export interface WizardProps {
  /** Translation function keyed by UI string key. */
  t: (key: string) => string;
  /** Current diagnostic snapshot from the server. */
  snapshot: Snapshot;
  /** Index of the currently active wizard step (1-based). */
  currentStepIndex: number;
  /** Base64 data URL of the QR pairing image, if available. */
  qrImage: string;
  /** mDNS service name displayed alongside the QR code. */
  serviceName: string;
  /** Manual pairing IP input value. */
  pairingIp: string;
  setPairingIp: React.Dispatch<React.SetStateAction<string>>;
  /** Manual pairing port input value. */
  pairingPort: string;
  setPairingPort: React.Dispatch<React.SetStateAction<string>>;
  /** Manual pairing code input value. */
  pairingCode: string;
  setPairingCode: React.Dispatch<React.SetStateAction<string>>;
  /** Connect endpoint IP input value. */
  connectIp: string;
  setConnectIp: React.Dispatch<React.SetStateAction<string>>;
  /** Connect endpoint port input value. */
  connectPort: string;
  setConnectPort: React.Dispatch<React.SetStateAction<string>>;
  /** Called when the user selects a transport (USB or WiFi). */
  onSelectTransport: (transport: 'usb' | 'wifi') => void;
  /** Called when the user selects a pairing method (QR or manual). */
  onSelectPairingMethod: (method: 'qr' | 'manual') => void;
  /** Submit handler for manual pairing. */
  onSubmitManualPair: () => void;
  /** Submit handler for the connect endpoint form. */
  onSubmitConnect: () => void;
  /** Submit handler for the USB connect action. */
  onSubmitUsbConnect: () => void;
  /** Whether the wizard is locked because sessions are active. */
  wizardLocked: boolean;
  /** Whether the pairing method radio group is disabled. */
  pairingMethodSelectionDisabled: boolean;
  /** Whether the connect endpoint step should be shown. */
  showConnectStep: boolean;
  /** Whether a suggested connect address is available. */
  hasSuggestedConnectAddress: boolean;
  /** Whether the current step is the connect discovery step. */
  isConnectDiscoveryStep: boolean;
  /** Whether the connect discovery loading indicator should be shown. */
  showConnectDiscoveryLoading: boolean;
  /** Whether the connect discovery warning alert should be shown. */
  showConnectDiscoveryWarning: boolean;
  /** Whether the connect lookup info alert is visible. */
  connectLookupInfoVisible: boolean;
  /** Whether the connect lookup info alert is fading out. */
  connectLookupInfoFadingOut: boolean;
  /** Text to display in the USB retry badge. */
  usbRetryBadgeText: string;
  /** Current USB connect attempt number (0 = no attempts yet). */
  usbAttemptNumber: number;
  /** Whether the section body is currently collapsed. */
  collapsed: boolean;
  /** Callback invoked when the user clicks the collapse/expand toggle. */
  onToggleCollapse: () => void;
}

/**
 * Wizard section of the admin UI.
 *
 * Renders the multi-step setup wizard containing the transport choice
 * (USB/WiFi), pairing method selection (QR/manual), QR code display,
 * manual pairing form, connect endpoint form, and associated lookup
 * info/warning alerts. When `wizardLocked` is true an overlay is shown
 * over the read-only wizard content.
 *
 * @param props - The {@link WizardProps} for the component.
 * @returns The wizard card element.
 */
export function Wizard({
  t,
  snapshot,
  currentStepIndex,
  qrImage,
  serviceName,
  pairingIp,
  setPairingIp,
  pairingPort,
  setPairingPort,
  pairingCode,
  setPairingCode,
  connectIp,
  setConnectIp,
  connectPort,
  setConnectPort,
  onSelectTransport,
  onSelectPairingMethod,
  onSubmitManualPair,
  onSubmitConnect,
  onSubmitUsbConnect,
  wizardLocked,
  pairingMethodSelectionDisabled,
  showConnectStep,
  connectLookupInfoVisible,
  connectLookupInfoFadingOut,
  showConnectDiscoveryWarning,
  usbRetryBadgeText,
  usbAttemptNumber,
  collapsed,
  onToggleCollapse,
}: WizardProps): React.ReactElement {
  const onTransportChange = useCallback(
    (event: { target: { value?: string } }) =>
      onSelectTransport((event.target.value ?? '') as 'usb' | 'wifi'),
    [onSelectTransport],
  );

  const onPairingMethodChange = useCallback(
    (event: { target: { value?: string } }) =>
      onSelectPairingMethod((event.target.value ?? '') as 'qr' | 'manual'),
    [onSelectPairingMethod],
  );

  const onPairingIpChange = useCallback(
    (e: React.ChangeEvent<HTMLInputElement>) => setPairingIp(e.target.value),
    [setPairingIp],
  );

  const onPairingPortChange = useCallback(
    (e: React.ChangeEvent<HTMLInputElement>) => setPairingPort(e.target.value),
    [setPairingPort],
  );

  const onPairingCodeChange = useCallback(
    (e: React.ChangeEvent<HTMLInputElement>) => setPairingCode(e.target.value),
    [setPairingCode],
  );

  const onConnectIpChange = useCallback(
    (e: React.ChangeEvent<HTMLInputElement>) => setConnectIp(e.target.value),
    [setConnectIp],
  );

  const onConnectPortChange = useCallback(
    (e: React.ChangeEvent<HTMLInputElement>) => setConnectPort(e.target.value),
    [setConnectPort],
  );

  return (
    <CollapsibleSection
      className="stacked-section"
      title={
        <Space>
          <WifiOutlined className="section-title-icon section-title-icon-wizard" />
          {t('wizard')}
        </Space>
      }
      collapsed={collapsed}
      onToggle={onToggleCollapse}
      t={t}
    >
      <div className={wizardLocked ? 'wizard-readonly-wrap' : ''}>
        <SimpleBar style={{ maxHeight: '64vh' }} autoHide={false}>
          <Space direction="vertical" size={20} style={{ width: '100%' }}>
            <Steps
              size="small"
              current={Math.max(0, currentStepIndex - 1)}
              items={[{ title: '' }, { title: '' }, { title: '' }, { title: '' }]}
            />

            <Card className="step-card" size="small">
              <Typography.Title level={5}>{t('chooseTransport')}</Typography.Title>
              <Radio.Group
                className="choice-group"
                optionType="button"
                buttonStyle="solid"
                disabled={wizardLocked}
                value={snapshot.transport}
                onChange={onTransportChange}
                options={[
                  { label: t('usb'), value: 'usb' },
                  { label: t('wifi'), value: 'wifi' },
                ]}
              />
            </Card>

            {!wizardLocked && snapshot.transport === 'usb' && (
              <Card className="step-card" size="small">
                <Typography.Title level={5}>{t('usbConnectStep')}</Typography.Title>
                <Typography.Paragraph type="secondary">{t('usbConnectHint')}</Typography.Paragraph>
                <Space size={10} wrap>
                  <AppButton
                    type="primary"
                    className="connect-action-btn"
                    icon={<UsbOutlined />}
                    onClick={onSubmitUsbConnect}
                    disabled={wizardLocked}
                  >
                    {t('usbConnectButton')}
                  </AppButton>
                  {usbAttemptNumber > 0 && <Tag color="purple">{usbRetryBadgeText}</Tag>}
                </Space>
              </Card>
            )}

            {!wizardLocked && snapshot.transport === 'wifi' && (
              <Card className="step-card" size="small">
                <Typography.Title level={5}>{t('choosePairing')}</Typography.Title>
                <Radio.Group
                  className="choice-group"
                  optionType="button"
                  buttonStyle="solid"
                  disabled={pairingMethodSelectionDisabled}
                  value={snapshot.pairingMethod}
                  onChange={onPairingMethodChange}
                  options={[
                    { label: t('qr'), value: 'qr' },
                    { label: t('manual'), value: 'manual' },
                  ]}
                />
              </Card>
            )}

            {!wizardLocked && snapshot.transport === 'wifi' && snapshot.pairingMethod === 'qr' && (
              <Card className="step-card" size="small">
                <Typography.Title level={5}>{t('qrStep')}</Typography.Title>
                {qrImage ? (
                  <img className="qr" src={qrImage} alt={t('qrImageAlt')} />
                ) : (
                  <Alert type="info" showIcon message={t('loadingQr')} />
                )}
                <Typography.Paragraph style={{ marginTop: 12 }}>
                  {t('serviceName')}:{' '}
                  <Typography.Text code>{serviceName || t('notAvailable')}</Typography.Text>
                </Typography.Paragraph>
              </Card>
            )}

            {!wizardLocked &&
              snapshot.transport === 'wifi' &&
              snapshot.pairingMethod === 'manual' && (
                <Card className="step-card" size="small">
                  <Typography.Title level={5}>{t('manualStep')}</Typography.Title>
                  <Row gutter={[10, 10]}>
                    <Col xs={24} md={12}>
                      <Input
                        value={pairingIp}
                        onChange={onPairingIpChange}
                        placeholder={t('pairingIpPlaceholder')}
                        disabled={wizardLocked}
                      />
                    </Col>
                    <Col xs={24} md={12}>
                      <Input
                        value={pairingPort}
                        onChange={onPairingPortChange}
                        placeholder={t('pairingPortPlaceholder')}
                        disabled={wizardLocked}
                      />
                    </Col>
                    <Col span={24}>
                      <Input
                        value={pairingCode}
                        onChange={onPairingCodeChange}
                        placeholder={t('pairingCodePlaceholder')}
                        disabled={wizardLocked}
                      />
                    </Col>
                  </Row>
                  <Divider style={{ margin: '12px 0' }} />
                  <AppButton
                    type="primary"
                    icon={<KeyOutlined />}
                    onClick={onSubmitManualPair}
                    disabled={wizardLocked}
                  >
                    {t('pairManual')}
                  </AppButton>
                </Card>
              )}

            {!wizardLocked && showConnectStep && (
              <Card className="step-card" size="small">
                <Typography.Title level={5}>{t('connectStep')}</Typography.Title>
                {connectLookupInfoVisible ? (
                  <Alert
                    style={{ marginBottom: 10 }}
                    className={`connect-lookup-info-alert${connectLookupInfoFadingOut ? ' is-fading-out' : ''}`}
                    type="info"
                    showIcon
                    icon={<Spin size="small" />}
                    message={t('connectLookupPending')}
                  />
                ) : null}
                {showConnectDiscoveryWarning ? (
                  <Alert
                    style={{ marginBottom: 10 }}
                    className="connect-lookup-warning-alert"
                    type="warning"
                    showIcon
                    message={t('connectLookupFailedManual')}
                  />
                ) : null}
                <Row gutter={[10, 10]}>
                  <Col xs={24} md={12}>
                    <Input
                      value={connectIp}
                      onChange={onConnectIpChange}
                      placeholder={t('connectIpPlaceholder')}
                      disabled={wizardLocked}
                    />
                  </Col>
                  <Col xs={24} md={12}>
                    <Input
                      value={connectPort}
                      onChange={onConnectPortChange}
                      placeholder={t('connectPortPlaceholder')}
                      disabled={wizardLocked}
                    />
                  </Col>
                </Row>
                <Divider style={{ margin: '12px 0' }} />
                <AppButton
                  type="primary"
                  className="connect-action-btn"
                  icon={<LinkOutlined />}
                  onClick={onSubmitConnect}
                  disabled={wizardLocked}
                >
                  {t('submitConnect')}
                </AppButton>
              </Card>
            )}
          </Space>
        </SimpleBar>
        {wizardLocked ? (
          <div className="wizard-readonly-overlay">
            <Typography.Text>{t('wizardLockedBySessions')}</Typography.Text>
          </div>
        ) : null}
      </div>
    </CollapsibleSection>
  );
}
