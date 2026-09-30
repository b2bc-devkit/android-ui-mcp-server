/**
 * Live Preview section component for the admin UI.
 *
 * Streams a live screen mirror of a connected Android device using the
 * scrcpy protocol: the Tauri backend pushes/starts the scrcpy server
 * on-device and relays raw H.264 packets over a native binary
 * `Channel<Vec<u8>>` (`start_live_preview`); the WebCodecs decoder
 * (`@yume-chan/scrcpy-decoder-webcodecs`) renders them to a canvas.
 * Click/drag on the canvas sends touch input back to the device via
 * short `inject_touch` / `inject_back` invoke commands.
 *
 * All session/decoder logic lives in {@link useLivePreview}; markup is
 * composed from {@link DeviceTabBar}, {@link HardwareControls}, and the
 * shared UI primitives.
 */

import {
  MobileOutlined,
  PlayCircleOutlined,
  StopOutlined,
} from '@ant-design/icons';
import { Select, Typography } from 'antd';
import type React from 'react';
import { memo, useMemo } from 'react';
import { useLivePreview } from '../hooks/useLivePreview.js';
import type { LivePreviewDevice } from '../utils/livePreviewDevices.js';
import { DeviceTabBar } from './DeviceTabBar.js';
import { HardwareControls } from './HardwareControls.js';
import { AppButton, CollapsibleSection, EmptyText, SectionTitle } from './ui/index.js';

const DEVICE_SELECT_STYLE: React.CSSProperties = { flex: 1, minWidth: 0, maxWidth: 320 };

// Re-exported for backward compatibility — the implementation lives in
// `../utils/livePreviewDevices.js` so callers (e.g. App.tsx) don't have to
// statically import this module and pull the decoder into the initial bundle.
export type { LivePreviewDevice } from '../utils/livePreviewDevices.js';
export { buildLivePreviewDevices } from '../utils/livePreviewDevices.js';

/**
 * Props for the {@link LivePreviewSection} component.
 */
export interface LivePreviewSectionProps {
  /** Translation function for the active locale. */
  t: (key: string) => string;
  /** Whether the section body is currently collapsed. */
  collapsed: boolean;
  /** Callback invoked when the user clicks the collapse/expand toggle. */
  onToggleCollapse: () => void;
  /** Currently connected devices (from active sessions and running emulators). */
  devices: LivePreviewDevice[];
  /** Serial of the device to preview, controlled externally (e.g. from Emulators section). */
  selectedSerial: string | null;
  /** Setter for the selected device serial. */
  setSelectedSerial: (serial: string | null) => void;
  /** Displays an error toast with a Details button. */
  showError: (
    title: string,
    details?: string | Error | unknown,
    options?: { t?: (key: string) => string },
  ) => void;
  /** When true, auto-starts the preview for `selectedSerial` immediately. */
  autoStart?: boolean;
  /** Called after an auto-start has been triggered (clears the flag). */
  onAutoStartConsumed?: () => void;
}

/**
 * Renders the "Running Devices" live preview tool window.
 *
 * @param props - The {@link LivePreviewSectionProps} for the component.
 * @returns The live preview section JSX element.
 */
export const LivePreviewSection = memo(({
  t,
  collapsed,
  onToggleCollapse,
  devices,
  selectedSerial,
  setSelectedSerial,
  showError: _showError,
  autoStart,
  onAutoStartConsumed,
}: LivePreviewSectionProps): React.ReactElement => {
  const {
    canvasMountRef,
    connectionState,
    errorMessage,
    hasCanvas,
    controlsDisabled,
    startPreview,
    stopPreview,
    onDeviceChange,
    actions,
    pointerHandlers,
  } = useLivePreview({ t, selectedSerial, setSelectedSerial, autoStart, onAutoStartConsumed });

  const isSupported = typeof globalThis.VideoDecoder !== 'undefined';

  const deviceOptions = useMemo(
    () => devices.map((device) => ({ value: device.serial, label: device.label })),
    [devices],
  );

  return (
    <CollapsibleSection
      className="is-fill live-preview-section"
      title={
        <SectionTitle icon={<MobileOutlined />} iconTone="livepreview">
          {t('livePreviewTitle')}
        </SectionTitle>
      }
      collapsed={collapsed}
      onToggle={onToggleCollapse}
      t={t}
    >
      {!isSupported ? (
        <Typography.Text type="warning" className="live-preview-unsupported">
          {t('livePreviewUnsupportedBrowser')}
        </Typography.Text>
      ) : (
        <div className="live-preview-body-wrap">
          <DeviceTabBar
            t={t}
            devices={devices}
            selectedSerial={selectedSerial}
            onDeviceChange={onDeviceChange}
          />

          <div className="live-preview-toolbar">
            <Select
              className="live-preview-device-select"
              style={DEVICE_SELECT_STYLE}
              size="small"
              placeholder={
                devices.length > 0
                  ? `${t('livePreviewSelectDevice')} (${devices.length} ${t('livePreviewDevicesAvailable')})`
                  : t('livePreviewSelectDevice')
              }
              value={selectedSerial || undefined}
              onChange={onDeviceChange}
              options={deviceOptions}
              notFoundContent={t('livePreviewNoDevices')}
            />
            {connectionState === 'connected' || connectionState === 'connecting' ? (
              <AppButton danger icon={<StopOutlined />} onClick={stopPreview}>
                {t('livePreviewStop')}
              </AppButton>
            ) : (
              <AppButton
                type="primary"
                icon={<PlayCircleOutlined />}
                onClick={startPreview}
                disabled={!selectedSerial}
              >
                {t('livePreviewStart')}
              </AppButton>
            )}
            <Typography.Text type="secondary" className="live-preview-status">
              {connectionState === 'connecting' && (errorMessage || t('livePreviewConnecting'))}
              {connectionState === 'connected' && t('livePreviewConnected')}
              {connectionState === 'idle' && t('livePreviewDisconnected')}
              {connectionState === 'error' && (errorMessage || t('livePreviewError'))}
            </Typography.Text>
          </div>

          <div className="live-preview-body">
            <div className="live-preview-stage">
              <div
                className="live-preview-canvas-mount"
                ref={canvasMountRef}
                onPointerDown={pointerHandlers.onPointerDown}
                onPointerMove={pointerHandlers.onPointerMove}
                onPointerUp={pointerHandlers.onPointerUp}
                onPointerCancel={pointerHandlers.onPointerUp}
              />
              {!hasCanvas && connectionState !== 'connected' && (
                <div className="live-preview-empty">
                  <EmptyText>
                    {devices.length === 0
                      ? t('livePreviewNoDevices')
                      : t('livePreviewSelectDevice')}
                  </EmptyText>
                </div>
              )}
            </div>

            <HardwareControls t={t} actions={actions} disabled={controlsDisabled} />
          </div>

          {connectionState === 'connected' && (
            <Typography.Paragraph className="live-preview-hint" type="secondary">
              {t('livePreviewControlHint')}
            </Typography.Paragraph>
          )}
        </div>
      )}
    </CollapsibleSection>
  );
});
