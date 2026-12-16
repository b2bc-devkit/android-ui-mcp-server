/**
 * `Wizard` — the "Connect to device" tool window.
 *
 * A thin shell that routes between the wizard steps defined in
 * {@link WizardSteps}: step 0 picks the connection target (emulator vs
 * physical), then the emulator path ({@link EmulatorStep}) or the physical
 * path ({@link TransportStep} → {@link UsbConnectStep} |
 * {@link PairingMethodStep} → {@link QrStep} | {@link ManualPairStep} →
 * {@link ConnectEndpointStep}) is shown. When `wizardLocked` is true a
 * read-only overlay covers the steps.
 */
import { Space, Typography } from 'antd';
import type React from 'react';
import { memo, useCallback, useState } from 'react';
import type { PairingMethodChoice, TransportChoice, WizardProgress } from '../types.js';
import { Codicon, CollapsibleSection, ScrollArea, SectionTitle } from './ui/index.js';
import {
  ConnectEndpointStep,
  ConnectTargetStep,
  EmulatorStep,
  ManualPairStep,
  PairingMethodStep,
  QrStep,
  TransportStep,
  UsbConnectStep,
  type WizardAvd,
} from './WizardSteps.js';
import { FULL_WIDTH_STYLE } from '../utils/styles.js';

const SIMPLEBAR_MAX_HEIGHT_STYLE: React.CSSProperties = { maxHeight: '64vh' };

export type { WizardAvd } from './WizardSteps.js';

/**
 * Props for the {@link Wizard} component.
 */
export interface WizardProps {
  /** Translation function keyed by UI string key. */
  t: (key: string) => string;
  /** Currently selected transport (USB or WiFi), or null. */
  transport: TransportChoice;
  /** Currently selected pairing method, or null. */
  pairingMethod: PairingMethodChoice;
  /** Structured wireless pairing/connection state machine progress. */
  wizardProgress: WizardProgress;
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
  /** Regenerate the QR pairing code (fresh credentials + image). */
  onRegenerateQr: () => void;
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
  /**
   * Key of the wizard action currently in flight (`'transport'` /
   * `'pairing-method'` / `'manual-pair'` / `'connect'` / `'usb-connect'`),
   * or null when idle. Submit buttons show a spinner for their own action
   * and all step controls are disabled while any action is in flight.
   */
  wizardActionInFlight: string | null;
  /** Whether the section body is currently collapsed. */
  collapsed: boolean;
  /** Callback invoked when the user clicks the collapse/expand toggle. */
  onToggleCollapse: () => void;
}

/**
 * Wizard section of the admin UI.
 *
 * @param props - The {@link WizardProps} for the component.
 * @returns The wizard card element.
 */
export const Wizard = memo(({
  t,
  transport,
  pairingMethod,
  wizardProgress,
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
  onRegenerateQr,
  wizardLocked,
  pairingMethodSelectionDisabled,
  showConnectStep,
  connectLookupInfoVisible,
  connectLookupInfoFadingOut,
  usbRetryBadgeText,
  usbAttemptNumber,
  avds,
  onConnectEmulator,
  emulatorConnectInFlight,
  wizardActionInFlight,
  collapsed,
  onToggleCollapse,
}: WizardProps): React.ReactElement => {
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

  const isPhysical = connectTarget === 'physical' && !wizardLocked;
  const wizardBusy = wizardActionInFlight !== null;
  const manualPairOperationInFlight =
    wizardProgress.method === 'manual' && wizardProgress.stage === 'pairing';
  const connectOperationInFlight =
    wizardProgress.stage === 'connecting' || wizardProgress.stage === 'verifying-online';
  const onRestartPairingDiscovery = useCallback(() => {
    void onSelectPairingMethod('manual');
  }, [onSelectPairingMethod]);

  return (
    <CollapsibleSection
      className="stacked-section"
      title={
        <SectionTitle icon={<Codicon name="plug" />} iconTone="wizard">
          {t('connectToDevice')}
        </SectionTitle>
      }
      collapsed={collapsed}
      onToggle={onToggleCollapse}
      t={t}
    >
      <div className={wizardLocked ? 'wizard-readonly-wrap' : ''}>
        <ScrollArea style={SIMPLEBAR_MAX_HEIGHT_STYLE} forceVisible={false}>
          <Space direction="vertical" size={10} style={FULL_WIDTH_STYLE}>
            <ConnectTargetStep
              t={t}
              connectTarget={connectTarget}
              onConnectTargetChange={onConnectTargetChange}
              disabled={wizardLocked}
            />

            {connectTarget === 'emulator' && !wizardLocked && (
              <EmulatorStep
                t={t}
                avds={avds}
                selectedEmulator={selectedEmulator}
                setSelectedEmulator={setSelectedEmulator}
                onConnectEmulator={onConnectEmulatorClick}
                emulatorConnectInFlight={emulatorConnectInFlight}
              />
            )}

            {isPhysical && (
              <TransportStep
                t={t}
                transport={transport}
                onTransportChange={onTransportChange}
                disabled={wizardLocked || wizardBusy}
              />
            )}

            {isPhysical && transport === 'usb' && (
              <UsbConnectStep
                t={t}
                onSubmitUsbConnect={onSubmitUsbConnect}
                disabled={wizardLocked || wizardBusy}
                loading={wizardActionInFlight === 'usb-connect'}
                usbAttemptNumber={usbAttemptNumber}
                usbRetryBadgeText={usbRetryBadgeText}
              />
            )}

            {isPhysical && transport === 'wifi' && (
              <PairingMethodStep
                t={t}
                pairingMethod={pairingMethod}
                onPairingMethodChange={onPairingMethodChange}
                disabled={pairingMethodSelectionDisabled || wizardBusy}
              />
            )}

            {isPhysical &&
              transport === 'wifi' &&
              pairingMethod === 'qr' && (
                <QrStep
                  t={t}
                  qrImage={qrImage}
                  serviceName={serviceName}
                  wizardProgress={wizardProgress}
                  onRegenerateQr={onRegenerateQr}
                  regenerating={wizardActionInFlight === 'regenerate-qr'}
                />
              )}

            {isPhysical &&
              transport === 'wifi' &&
              pairingMethod === 'manual' && (
                <ManualPairStep
                  t={t}
                  pairingIp={pairingIp}
                  pairingPort={pairingPort}
                  pairingCode={pairingCode}
                  setPairingIp={setPairingIp}
                  setPairingPort={setPairingPort}
                  setPairingCode={setPairingCode}
                  onSubmitManualPair={onSubmitManualPair}
                  onRestartPairingDiscovery={onRestartPairingDiscovery}
                  wizardProgress={wizardProgress}
                  disabled={wizardLocked || wizardBusy || manualPairOperationInFlight}
                  loading={
                    wizardActionInFlight === 'manual-pair' || manualPairOperationInFlight
                  }
                />
              )}

            {isPhysical && showConnectStep && (
              <ConnectEndpointStep
                t={t}
                connectIp={connectIp}
                connectPort={connectPort}
                setConnectIp={setConnectIp}
                setConnectPort={setConnectPort}
                onSubmitConnect={onSubmitConnect}
                wizardProgress={wizardProgress}
                disabled={wizardLocked || wizardBusy || connectOperationInFlight}
                loading={wizardActionInFlight === 'connect' || connectOperationInFlight}
                connectLookupInfoVisible={connectLookupInfoVisible}
                connectLookupInfoFadingOut={connectLookupInfoFadingOut}
              />
            )}
          </Space>
        </ScrollArea>
        {wizardLocked ? (
          <div className="wizard-readonly-overlay">
            <div className="wizard-locked-card">
              <Codicon name="lock" />
              <div className="wizard-locked-copy">
                <Typography.Text className="wizard-locked-title">
                  {t('wizardLockedBySessions')}
                </Typography.Text>
                <Typography.Text type="secondary" className="wizard-locked-hint">
                  {t('wizardLockedBySessionsHint')}
                </Typography.Text>
              </div>
            </div>
          </div>
        ) : null}
      </div>
    </CollapsibleSection>
  );
});
