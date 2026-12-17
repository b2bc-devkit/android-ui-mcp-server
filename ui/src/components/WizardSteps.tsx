/**
 * Wizard step bodies — one component per step of the "Connect to device"
 * wizard, each wrapped in a {@link WizardStepCard}.
 *
 * Steps:
 *   - {@link ConnectTargetStep} — emulator vs physical device
 *   - {@link EmulatorStep} — pick an AVD to start + connect
 *   - {@link TransportStep} — USB vs WiFi
 *   - {@link UsbConnectStep} — connect over USB cable
 *   - {@link PairingMethodStep} — QR vs manual pairing
 *   - {@link QrStep} — QR code + mDNS service name
 *   - {@link ManualPairStep} — IP/port/pairing-code form
 *   - {@link ConnectEndpointStep} — device IP:PORT + discovery alerts
 */
import {
  Alert,
  Col,
  Divider,
  Image,
  Input,
  Radio,
  Row,
  Select,
  Space,
  Tag,
  Typography,
} from 'antd';
import type React from 'react';
import { useCallback, useMemo, useState } from 'react';
import { Codicon, AppButton, EmptyText, IconButton } from './ui/index.js';
import { WizardStepCard } from './WizardStepCard.js';
import { FULL_WIDTH_STYLE } from '../utils/styles.js';
import type { WizardProgress } from '../types.js';
import { wizardIssueForProgress, type WizardIssue } from '../utils/wizardProgress.js';

const PARAGRAPH_MARGIN_TOP_12_STYLE: React.CSSProperties = { marginTop: 12 };
const DIVIDER_MARGIN_STYLE: React.CSSProperties = { margin: '12px 0' };
const ALERT_MARGIN_BOTTOM_10_STYLE: React.CSSProperties = { marginBottom: 10 };
const ROW_GUTTER_10: [number, number] = [10, 10];

/** A single AVD entry for the emulator connection step. */
export interface WizardAvd {
  name: string;
  running: boolean;
  serial: string | null;
}

type Translate = (key: string) => string;

const WIZARD_ISSUE_ICONS = {
  warning: <Codicon name="warning" />,
  error: <Codicon name="error" />,
} as const;

interface WizardIssueAlertProps {
  t: Translate;
  issue: WizardIssue | null;
  onRetry?: () => void;
  retryLoading?: boolean;
  retryDisabled?: boolean;
}

/** Persistent localized failure card embedded in the wizard step that owns recovery. */
function WizardIssueAlert({
  t,
  issue,
  onRetry,
  retryLoading = false,
  retryDisabled = false,
}: WizardIssueAlertProps): React.ReactElement | null {
  if (!issue) return null;
  return (
    <Alert
      style={ALERT_MARGIN_BOTTOM_10_STYLE}
      className="wizard-issue-alert"
      type={issue.severity}
      showIcon
      icon={WIZARD_ISSUE_ICONS[issue.severity]}
      message={t(issue.titleKey)}
      description={
        <Space direction="vertical" size={4}>
          <Typography.Text>{t(issue.actionKey)}</Typography.Text>
          {issue.detail ? (
            <Typography.Text type="secondary">{issue.detail}</Typography.Text>
          ) : null}
        </Space>
      }
      action={
        issue.retryable && onRetry ? (
          <AppButton
            size="small"
            icon={<Codicon name="refresh" />}
            onClick={onRetry}
            loading={retryLoading}
            disabled={retryDisabled}
          >
            {t('wizardRetry')}
          </AppButton>
        ) : undefined
      }
    />
  );
}

// ─── Step 0: connection target ────────────────────────────────────────────

/** Props for {@link ConnectTargetStep}. */
export interface ConnectTargetStepProps {
  t: Translate;
  connectTarget: 'emulator' | 'physical' | null;
  onConnectTargetChange: (e: { target: { value?: string } }) => void;
  disabled: boolean;
}

/** Step 0 — choose whether to connect an emulator or a physical device. */
export function ConnectTargetStep({
  t,
  connectTarget,
  onConnectTargetChange,
  disabled,
}: ConnectTargetStepProps): React.ReactElement {
  const connectTargetOptions = useMemo(
    () => [
      { label: t('connectTargetEmulator'), value: 'emulator' },
      { label: t('connectTargetPhysical'), value: 'physical' },
    ],
    [t],
  );

  return (
    <WizardStepCard title={t('connectToDeviceStep')}>
      <Radio.Group
        className="choice-group"
        optionType="button"
        buttonStyle="solid"
        disabled={disabled}
        value={connectTarget}
        onChange={onConnectTargetChange}
        options={connectTargetOptions}
      />
    </WizardStepCard>
  );
}

// ─── Emulator path ────────────────────────────────────────────────────────

/** Props for {@link EmulatorStep}. */
export interface EmulatorStepProps {
  t: Translate;
  avds: WizardAvd[];
  selectedEmulator: string | null;
  setSelectedEmulator: (value: string | null) => void;
  onConnectEmulator: () => void;
  emulatorConnectInFlight: boolean;
}

/** Emulator path — pick an AVD from the dropdown and start+connect to it. */
export function EmulatorStep({
  t,
  avds,
  selectedEmulator,
  setSelectedEmulator,
  onConnectEmulator,
  emulatorConnectInFlight,
}: EmulatorStepProps): React.ReactElement {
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
    <WizardStepCard title={t('selectEmulator')}>
      {avds.length === 0 ? (
        <EmptyText>{t('noEmulatorsAvailable')}</EmptyText>
      ) : (
        <Space direction="vertical" size={12} style={FULL_WIDTH_STYLE}>
          <Select
            style={FULL_WIDTH_STYLE}
            placeholder={t('selectEmulator')}
            value={selectedEmulator || undefined}
            onChange={setSelectedEmulator}
            options={emulatorOptions}
            suffixIcon={<Codicon name="chevron-down" />}
          />
          <AppButton
            type="primary"
            icon={<Codicon name="play-circle" />}
            onClick={onConnectEmulator}
            disabled={!selectedEmulator || emulatorConnectInFlight}
            loading={emulatorConnectInFlight}
          >
            {t('connectEmulator')}
          </AppButton>
        </Space>
      )}
    </WizardStepCard>
  );
}

// ─── Physical path: transport choice ─────────────────────────────────────

/** Props for {@link TransportStep}. */
export interface TransportStepProps {
  t: Translate;
  transport: string | null;
  onTransportChange: (e: { target: { value?: string } }) => void;
  disabled: boolean;
}

/** Physical path step 1 — choose USB or WiFi transport. */
export function TransportStep({
  t,
  transport,
  onTransportChange,
  disabled,
}: TransportStepProps): React.ReactElement {
  const transportOptions = useMemo(
    () => [
      { label: t('usb'), value: 'usb' },
      { label: t('wifi'), value: 'wifi' },
    ],
    [t],
  );

  return (
    <WizardStepCard title={t('chooseTransport')}>
      <Radio.Group
        className="choice-group"
        optionType="button"
        buttonStyle="solid"
        disabled={disabled}
        value={transport}
        onChange={onTransportChange}
        options={transportOptions}
      />
    </WizardStepCard>
  );
}

/** Props for {@link UsbConnectStep}. */
export interface UsbConnectStepProps {
  t: Translate;
  onSubmitUsbConnect: () => void;
  disabled: boolean;
  /** Whether the USB connect request is currently in flight. */
  loading: boolean;
  usbAttemptNumber: number;
  usbRetryBadgeText: string;
}

/** Physical path (USB) — one-click cable connect with retry badge. */
export function UsbConnectStep({
  t,
  onSubmitUsbConnect,
  disabled,
  loading,
  usbAttemptNumber,
  usbRetryBadgeText,
}: UsbConnectStepProps): React.ReactElement {
  return (
    <WizardStepCard title={t('usbConnectStep')}>
      <Typography.Paragraph type="secondary">{t('usbConnectHint')}</Typography.Paragraph>
      <Space size={10} wrap>
        <AppButton
          type="primary"
          className="connect-action-btn"
          icon={<Codicon name="vm-connect" />}
          onClick={onSubmitUsbConnect}
          disabled={disabled}
          loading={loading}
        >
          {t('usbConnectButton')}
        </AppButton>
        {usbAttemptNumber > 0 && <Tag color="purple">{usbRetryBadgeText}</Tag>}
      </Space>
    </WizardStepCard>
  );
}

// ─── Physical path: pairing ───────────────────────────────────────────────

/** Props for {@link PairingMethodStep}. */
export interface PairingMethodStepProps {
  t: Translate;
  pairingMethod: string | null | undefined;
  onPairingMethodChange: (e: { target: { value?: string } }) => void;
  disabled: boolean;
}

/** Physical path (WiFi) — choose QR pairing, manual pairing or skip pairing
 * entirely for an already-paired device (direct connect-endpoint entry). */
export function PairingMethodStep({
  t,
  pairingMethod,
  onPairingMethodChange,
  disabled,
}: PairingMethodStepProps): React.ReactElement {
  const pairingMethodOptions = useMemo(
    () => [
      { label: t('qr'), value: 'qr' },
      { label: t('manual'), value: 'manual' },
      { label: t('skipPairing'), value: 'skip' },
    ],
    [t],
  );

  return (
    <WizardStepCard title={t('choosePairing')}>
      <Radio.Group
        className="choice-group"
        optionType="button"
        buttonStyle="solid"
        disabled={disabled}
        value={pairingMethod}
        onChange={onPairingMethodChange}
        options={pairingMethodOptions}
      />
    </WizardStepCard>
  );
}

/** Props for {@link QrStep}. */
export interface QrStepProps {
  t: Translate;
  qrImage: string;
  serviceName: string;
  /** Structured pairing state machine progress for inline failures. */
  wizardProgress: WizardProgress;
  /** Regenerate the QR pairing code (fresh credentials + image). */
  onRegenerateQr: () => void;
  /** Whether a QR regeneration request is currently in flight. */
  regenerating: boolean;
}

/** Physical path (WiFi + QR) — show the pairing QR code and service name. */
export function QrStep({
  t,
  qrImage,
  serviceName,
  wizardProgress,
  onRegenerateQr,
  regenerating,
}: QrStepProps): React.ReactElement {
  const issue = useMemo(() => wizardIssueForProgress(wizardProgress), [wizardProgress]);
  const pairingIssue = issue?.step === 'pairing' ? issue : null;

  return (
    <WizardStepCard title={t('qrStep')}>
      <WizardIssueAlert
        t={t}
        issue={pairingIssue}
        onRetry={onRegenerateQr}
        retryLoading={regenerating}
      />
      {qrImage ? (
        <div className="qr-wrap">
          <Image className="qr" src={qrImage} alt={t('qrImageAlt')} preview={false} />
          <IconButton
            className="qr-refresh"
            icon={<Codicon name="refresh" />}
            onClick={onRegenerateQr}
            title={t('qrRefresh')}
            loading={regenerating}
            testId="qr-refresh"
          />
        </div>
      ) : (
        <Alert type="info" showIcon icon={<Codicon name="loading" spin />} message={t('loadingQr')} />
      )}
      <Typography.Paragraph style={PARAGRAPH_MARGIN_TOP_12_STYLE}>
        {t('serviceName')}:{' '}
        <Typography.Text code>{serviceName || t('notAvailable')}</Typography.Text>
      </Typography.Paragraph>
    </WizardStepCard>
  );
}

/** Props for {@link ManualPairStep}. */
export interface ManualPairStepProps {
  t: Translate;
  pairingIp: string;
  pairingPort: string;
  pairingCode: string;
  setPairingIp: (value: string) => void;
  setPairingPort: (value: string) => void;
  setPairingCode: (value: string) => void;
  onSubmitManualPair: () => void;
  /** Restart manual pairing-endpoint discovery after a discovery timeout. */
  onRestartPairingDiscovery: () => void;
  /** Structured pairing state machine progress for inline failures. */
  wizardProgress: WizardProgress;
  disabled: boolean;
  /** Whether the manual pair request is currently in flight. */
  loading: boolean;
}

/** Physical path (WiFi + manual) — IP/port/pairing-code form. */
export function ManualPairStep({
  t,
  pairingIp,
  pairingPort,
  pairingCode,
  setPairingIp,
  setPairingPort,
  setPairingCode,
  onSubmitManualPair,
  onRestartPairingDiscovery,
  wizardProgress,
  disabled,
  loading,
}: ManualPairStepProps): React.ReactElement {
  const issue = useMemo(() => wizardIssueForProgress(wizardProgress), [wizardProgress]);
  const pairingIssue = issue?.step === 'pairing' ? issue : null;
  const [dismissedIssueKey, setDismissedIssueKey] = useState<string | null>(null);
  const visibleIssue =
    pairingIssue && pairingIssue.key !== dismissedIssueKey ? pairingIssue : null;
  const dismissCurrentIssue = useCallback(() => {
    if (pairingIssue) setDismissedIssueKey(pairingIssue.key);
  }, [pairingIssue]);
  const onPairingIpChange = useCallback(
    (e: React.ChangeEvent<HTMLInputElement>) => {
      dismissCurrentIssue();
      setPairingIp(e.target.value);
    },
    [dismissCurrentIssue, setPairingIp],
  );
  const onPairingPortChange = useCallback(
    (e: React.ChangeEvent<HTMLInputElement>) => {
      dismissCurrentIssue();
      setPairingPort(e.target.value);
    },
    [dismissCurrentIssue, setPairingPort],
  );
  const onPairingCodeChange = useCallback(
    (e: React.ChangeEvent<HTMLInputElement>) => {
      dismissCurrentIssue();
      setPairingCode(e.target.value);
    },
    [dismissCurrentIssue, setPairingCode],
  );
  const onRetryIssue = useCallback(() => {
    if (visibleIssue?.kind === 'pairing-discovery-timeout') {
      onRestartPairingDiscovery();
    } else {
      onSubmitManualPair();
    }
  }, [visibleIssue, onRestartPairingDiscovery, onSubmitManualPair]);

  return (
    <WizardStepCard title={t('manualStep')}>
      <WizardIssueAlert
        t={t}
        issue={visibleIssue}
        onRetry={onRetryIssue}
        retryLoading={loading}
        retryDisabled={disabled}
      />
      <Row gutter={ROW_GUTTER_10}>
        <Col xs={24} md={12}>
          <Input
            value={pairingIp}
            onChange={onPairingIpChange}
            placeholder={t('pairingIpPlaceholder')}
            disabled={disabled}
          />
        </Col>
        <Col xs={24} md={12}>
          <Input
            value={pairingPort}
            onChange={onPairingPortChange}
            placeholder={t('pairingPortPlaceholder')}
            disabled={disabled}
          />
        </Col>
        <Col span={24}>
          <Input
            value={pairingCode}
            onChange={onPairingCodeChange}
            placeholder={t('pairingCodePlaceholder')}
            disabled={disabled}
          />
        </Col>
      </Row>
      <Divider style={DIVIDER_MARGIN_STYLE} />
      <AppButton
        type="primary"
        icon={<Codicon name="key" />}
        onClick={onSubmitManualPair}
        disabled={disabled}
        loading={loading}
      >
        {t('pairManual')}
      </AppButton>
    </WizardStepCard>
  );
}

// ─── Connect endpoint step ────────────────────────────────────────────────

/** Props for {@link ConnectEndpointStep}. */
export interface ConnectEndpointStepProps {
  t: Translate;
  connectIp: string;
  connectPort: string;
  setConnectIp: (value: string) => void;
  setConnectPort: (value: string) => void;
  onSubmitConnect: () => void;
  /** Structured pairing state machine progress for inline failures. */
  wizardProgress: WizardProgress;
  disabled: boolean;
  /** Whether the connect request is currently in flight. */
  loading: boolean;
  connectLookupInfoVisible: boolean;
  connectLookupInfoFadingOut: boolean;
}

/** Physical path (WiFi, after pairing) — enter the device IP:PORT to connect. */
export function ConnectEndpointStep({
  t,
  connectIp,
  connectPort,
  setConnectIp,
  setConnectPort,
  onSubmitConnect,
  wizardProgress,
  disabled,
  loading,
  connectLookupInfoVisible,
  connectLookupInfoFadingOut,
}: ConnectEndpointStepProps): React.ReactElement {
  const issue = useMemo(() => wizardIssueForProgress(wizardProgress), [wizardProgress]);
  const connectIssue = issue?.step === 'connect' ? issue : null;
  const [dismissedIssueKey, setDismissedIssueKey] = useState<string | null>(null);
  const visibleIssue =
    connectIssue && connectIssue.key !== dismissedIssueKey ? connectIssue : null;
  const dismissCurrentIssue = useCallback(() => {
    if (connectIssue) setDismissedIssueKey(connectIssue.key);
  }, [connectIssue]);
  const onConnectIpChange = useCallback(
    (e: React.ChangeEvent<HTMLInputElement>) => {
      dismissCurrentIssue();
      setConnectIp(e.target.value);
    },
    [dismissCurrentIssue, setConnectIp],
  );
  const onConnectPortChange = useCallback(
    (e: React.ChangeEvent<HTMLInputElement>) => {
      dismissCurrentIssue();
      setConnectPort(e.target.value);
    },
    [dismissCurrentIssue, setConnectPort],
  );

  return (
    <WizardStepCard title={t('connectStep')}>
      <WizardIssueAlert
        t={t}
        issue={visibleIssue}
        onRetry={onSubmitConnect}
        retryLoading={loading}
        retryDisabled={disabled}
      />
      {connectLookupInfoVisible ? (
        <Alert
          style={ALERT_MARGIN_BOTTOM_10_STYLE}
          className={`connect-lookup-info-alert${connectLookupInfoFadingOut ? ' is-fading-out' : ''}`}
          type="info"
          showIcon
          icon={<Codicon name="loading" spin />}
          message={t('connectLookupPending')}
        />
      ) : null}
      <Row gutter={ROW_GUTTER_10}>
        <Col xs={24} md={12}>
          <Input
            value={connectIp}
            onChange={onConnectIpChange}
            placeholder={t('connectIpPlaceholder')}
            disabled={disabled}
          />
        </Col>
        <Col xs={24} md={12}>
          <Input
            value={connectPort}
            onChange={onConnectPortChange}
            placeholder={t('connectPortPlaceholder')}
            disabled={disabled}
          />
        </Col>
      </Row>
      <Divider style={DIVIDER_MARGIN_STYLE} />
      <AppButton
        type="primary"
        className="connect-action-btn"
        icon={<Codicon name="link" />}
        onClick={onSubmitConnect}
        disabled={disabled}
        loading={loading}
      >
        {t('submitConnect')}
      </AppButton>
    </WizardStepCard>
  );
}
