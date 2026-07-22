import {
  ApiOutlined,
  KeyOutlined,
  LinkOutlined,
  PlayCircleOutlined,
  UsbOutlined,
} from '@ant-design/icons';
import {
  Alert,
  Card,
  Col,
  Divider,
  Input,
  Radio,
  Row,
  Select,
  Space,
  Spin,
  Tag,
  Typography,
} from 'antd';
import type React from 'react';
import { useCallback, useMemo, useState } from 'react';
import SimpleBar from 'simplebar-react';
import type { Snapshot } from '../types.js';
import { AppButton } from './AppButton.js';
import { CollapsibleSection } from './CollapsibleSection.js';

const SIMPLEBAR_MAX_HEIGHT_STYLE: React.CSSProperties = { maxHeight: '64vh' };
const FULL_WIDTH_STYLE: React.CSSProperties = { width: '100%' };
const SELECT_FULL_WIDTH_STYLE: React.CSSProperties = { width: '100%' };
const PARAGRAPH_MARGIN_TOP_12_STYLE: React.CSSProperties = { marginTop: 12 };
const DIVIDER_MARGIN_STYLE: React.CSSProperties = { margin: '12px 0' };
const ALERT_MARGIN_BOTTOM_10_STYLE: React.CSSProperties = { marginBottom: 10 };
const ROW_GUTTER_10: [number, number] = [10, 10];

/** A single AVD entry for the emulator connection step. */
interface WizardAvd {
  name: string;
  running: boolean;
  serial: string | null;
}

/**
 * Props for the {@link Wizard} component.
 */
export interface WizardProps {
  /** Translation function keyed by UI string key. */
  t: (key: string) => string;
  /** Current diagnostic snapshot from the server. */
  snapshot: Snapshot;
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
  /** Available emulators (AVDs) for the emulator connection step. */
  avds: WizardAvd[];
  /** Called when the user picks an emulator and wants to start+connect to it. */
  onConnectEmulator: (avdName: string) => void;
  /** Whether an emulator start+connect action is in flight. */
  emulatorConnectInFlight: boolean;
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
  avds,
  onConnectEmulator,
  emulatorConnectInFlight,
  collapsed,
  onToggleCollapse,
}: WizardProps): React.ReactElement {
  // Local UI state for the initial "connect to" choice (emulator vs physical).
  // This is purely a frontend routing decision — it doesn't affect the backend
  // setup phase until the user takes an action (start emulator or pick transport).
  const [connectTarget, setConnectTarget] = useState<'emulator' | 'physical' | null>(null);
  const [selectedEmulator, setSelectedEmulator] = useState<string | null>(null);

  const onConnectEmulatorClick = useCallback(() => {
    if (selectedEmulator) onConnectEmulator(selectedEmulator);
  }, [selectedEmulator, onConnectEmulator]);

  const onConnectTargetChange = useCallback(
    (e: { target: { value?: string } }) =>
      setConnectTarget((e.target.value ?? '') as 'emulator' | 'physical'),
    [],
  );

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

  const connectTargetOptions = useMemo(
    () => [
      { label: t('connectTargetEmulator'), value: 'emulator' },
      { label: t('connectTargetPhysical'), value: 'physical' },
    ],
    [t],
  );

  const transportOptions = useMemo(
    () => [
      { label: t('usb'), value: 'usb' },
      { label: t('wifi'), value: 'wifi' },
    ],
    [t],
  );

  const pairingMethodOptions = useMemo(
    () => [
      { label: t('qr'), value: 'qr' },
      { label: t('manual'), value: 'manual' },
    ],
    [t],
  );

  const emulatorOptions = useMemo(
    () =>
      avds.map((avd) => ({
        value: avd.name,
        label: (
          <Space size={6}>
            <Typography.Text>{avd.name}</Typography.Text>
            <Tag color={avd.running ? 'green' : 'default'}>
              {avd.running ? t('emulatorsStatusRunning') : t('emulatorsStatusStopped')}
            </Tag>
          </Space>
        ),
      })),
    [avds, t],
  );

  return (
    <CollapsibleSection
      className="stacked-section"
      title={
        <Space>
          <ApiOutlined className="section-title-icon section-title-icon-wizard" />
          {t('connectToDevice')}
        </Space>
      }
      collapsed={collapsed}
      onToggle={onToggleCollapse}
      t={t}
    >
      <div className={wizardLocked ? 'wizard-readonly-wrap' : ''}>
        <SimpleBar style={SIMPLEBAR_MAX_HEIGHT_STYLE} autoHide={false}>
          <Space direction="vertical" size={20} style={FULL_WIDTH_STYLE}>
            {/* Step 0: choose connection target — Emulator or Physical device */}
            <Card className="step-card" size="small">
              <Typography.Title level={5}>{t('connectToDeviceStep')}</Typography.Title>
              <Radio.Group
                className="choice-group"
                optionType="button"
                buttonStyle="solid"
                disabled={wizardLocked}
                value={connectTarget}
                onChange={onConnectTargetChange}
                options={connectTargetOptions}
              />
            </Card>

            {/* Emulator path: list AVDs and connect */}
            {connectTarget === 'emulator' && !wizardLocked && (
              <Card className="step-card" size="small">
                <Typography.Title level={5}>{t('selectEmulator')}</Typography.Title>
                {avds.length === 0 ? (
                  <Typography.Text type="secondary">{t('noEmulatorsAvailable')}</Typography.Text>
                ) : (
                  <Space direction="vertical" size={12} style={FULL_WIDTH_STYLE}>
                    <Select
                      style={SELECT_FULL_WIDTH_STYLE}
                      placeholder={t('selectEmulator')}
                      value={selectedEmulator || undefined}
                      onChange={setSelectedEmulator}
                      options={emulatorOptions}
                    />
                    <AppButton
                      type="primary"
                      icon={<PlayCircleOutlined />}
                      onClick={onConnectEmulatorClick}
                      disabled={!selectedEmulator || emulatorConnectInFlight}
                      loading={emulatorConnectInFlight}
                    >
                      {t('connectEmulator')}
                    </AppButton>
                  </Space>
                )}
              </Card>
            )}

            {/* Physical device path: existing transport + pairing flow */}
            {connectTarget === 'physical' && !wizardLocked && (
              <Card className="step-card" size="small">
                <Typography.Title level={5}>{t('chooseTransport')}</Typography.Title>
                <Radio.Group
                  className="choice-group"
                  optionType="button"
                  buttonStyle="solid"
                  disabled={wizardLocked}
                  value={snapshot.transport}
                  onChange={onTransportChange}
                  options={transportOptions}
                />
              </Card>
            )}

            {connectTarget === 'physical' && !wizardLocked && snapshot.transport === 'usb' && (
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

            {connectTarget === 'physical' && !wizardLocked && snapshot.transport === 'wifi' && (
              <Card className="step-card" size="small">
                <Typography.Title level={5}>{t('choosePairing')}</Typography.Title>
                <Radio.Group
                  className="choice-group"
                  optionType="button"
                  buttonStyle="solid"
                  disabled={pairingMethodSelectionDisabled}
                  value={snapshot.pairingMethod}
                  onChange={onPairingMethodChange}
                  options={pairingMethodOptions}
                />
              </Card>
            )}

            {connectTarget === 'physical' &&
              !wizardLocked &&
              snapshot.transport === 'wifi' &&
              snapshot.pairingMethod === 'qr' && (
                <Card className="step-card" size="small">
                  <Typography.Title level={5}>{t('qrStep')}</Typography.Title>
                  {qrImage ? (
                    <img className="qr" src={qrImage} alt={t('qrImageAlt')} />
                  ) : (
                    <Alert type="info" showIcon message={t('loadingQr')} />
                  )}
                  <Typography.Paragraph style={PARAGRAPH_MARGIN_TOP_12_STYLE}>
                    {t('serviceName')}:{' '}
                    <Typography.Text code>{serviceName || t('notAvailable')}</Typography.Text>
                  </Typography.Paragraph>
                </Card>
              )}

            {connectTarget === 'physical' &&
              !wizardLocked &&
              snapshot.transport === 'wifi' &&
              snapshot.pairingMethod === 'manual' && (
                <Card className="step-card" size="small">
                  <Typography.Title level={5}>{t('manualStep')}</Typography.Title>
                  <Row gutter={ROW_GUTTER_10}>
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
                  <Divider style={DIVIDER_MARGIN_STYLE} />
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

            {connectTarget === 'physical' && !wizardLocked && showConnectStep && (
              <Card className="step-card" size="small">
                <Typography.Title level={5}>{t('connectStep')}</Typography.Title>
                {connectLookupInfoVisible ? (
                  <Alert
                    style={ALERT_MARGIN_BOTTOM_10_STYLE}
                    className={`connect-lookup-info-alert${connectLookupInfoFadingOut ? ' is-fading-out' : ''}`}
                    type="info"
                    showIcon
                    icon={<Spin size="small" />}
                    message={t('connectLookupPending')}
                  />
                ) : null}
                {showConnectDiscoveryWarning ? (
                  <Alert
                    style={ALERT_MARGIN_BOTTOM_10_STYLE}
                    className="connect-lookup-warning-alert"
                    type="warning"
                    showIcon
                    message={t('connectLookupFailedManual')}
                  />
                ) : null}
                <Row gutter={ROW_GUTTER_10}>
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
                <Divider style={DIVIDER_MARGIN_STYLE} />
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
