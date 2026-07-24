/**
 * Live Preview section component for the admin UI.
 *
 * Streams a live screen mirror of a connected Android device using the
 * scrcpy protocol: the Tauri backend pushes/starts the scrcpy server
 * on-device and relays raw H.264 packets over a native binary
 * `Channel<Vec<u8>>` (`start_live_preview`); this component decodes them
 * in the WebView via the WebCodecs API
 * (`@yume-chan/scrcpy-decoder-webcodecs`) and renders them to a canvas.
 * Click/drag on the canvas sends touch input back to the device via
 * short `inject_touch` / `inject_back` invoke commands.
 */

import {
  ArrowLeftOutlined,
  CameraOutlined,
  CaretDownOutlined,
  CaretUpOutlined,
  DesktopOutlined,
  HomeOutlined,
  MobileOutlined,
  PlayCircleOutlined,
  PoweroffOutlined,
  ReloadOutlined,
  StopOutlined,
  UnorderedListOutlined,
} from '@ant-design/icons';
import { ScrcpyVideoCodecId } from '@yume-chan/scrcpy';
import {
  BitmapVideoFrameRenderer,
  WebCodecsVideoDecoder,
  WebGLVideoFrameRenderer,
} from '@yume-chan/scrcpy-decoder-webcodecs';
import { Select, Space, Tooltip, Typography } from 'antd';
import type React from 'react';
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { nativeClient } from '../nativeClient.js';
import type { ActiveSession } from '../types.js';
import { AppButton } from './AppButton.js';
import { CollapsibleSection } from './CollapsibleSection.js';

const TOOLBAR_COMPACT_STYLE: React.CSSProperties = { flex: 1, minWidth: 240 };
const DEVICE_SELECT_STYLE: React.CSSProperties = { flex: 1 };

/** A device entry offered in the Live Preview device selector. */
export interface LivePreviewDevice {
  serial: string;
  label: string;
}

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

type ConnectionState = 'idle' | 'connecting' | 'connected' | 'error';

/**
 * Renders the "Podgląd na żywo" (Live Preview) section of the admin UI.
 *
 * @param props - The {@link LivePreviewSectionProps} for the component.
 * @returns The live preview section JSX element.
 */
export function LivePreviewSection({
  t,
  collapsed,
  onToggleCollapse,
  devices,
  selectedSerial,
  setSelectedSerial,
  showError: _showError,
  autoStart,
  onAutoStartConsumed,
}: LivePreviewSectionProps): React.ReactElement {
  const stageRef = useRef<HTMLDivElement | null>(null);
  const canvasMountRef = useRef<HTMLDivElement | null>(null);
  /// Serial of the currently active preview session — `null` when idle.
  const activeSerialRef = useRef<string | null>(null);
  /// Tracks whether we've already marked the preview as "connected" after the
  /// first frame, so we don't log/spam on every subsequent frame. Using a ref
  /// (not state) avoids stale-closure issues in the `handleFrame` callback.
  const firstFrameSeenRef = useRef(false);
  const decoderRef = useRef<WebCodecsVideoDecoder | null>(null);
  const writerRef = useRef<ReturnType<WebCodecsVideoDecoder['writable']['getWriter']> | null>(null);
  const pointerActiveRef = useRef(false);
  // Coalescing for touch `move` events: pointermove fires per pixel of
  // movement, which would flood the IPC channel. We batch moves and flush
  // at most one per animation frame (≈16ms). `down`/`up`/`cancel` are never
  // coalesced — they must be delivered immediately to start/end a gesture.
  const pendingMoveRef = useRef<{ x: number; y: number } | null>(null);
  const rafIdRef = useRef<number | null>(null);

  const [connectionState, setConnectionState] = useState<ConnectionState>('idle');
  const [errorMessage, setErrorMessage] = useState<string | null>(null);
  const [hasCanvas, setHasCanvas] = useState(false);

  const isSupported = typeof globalThis.VideoDecoder !== 'undefined';

  const teardown = useCallback(() => {
    const serial = activeSerialRef.current;
    console.debug('[LivePreviewSection] teardown: stopping preview', { serial });
    activeSerialRef.current = null;
    firstFrameSeenRef.current = false;
    if (serial) {
      void nativeClient.stopLivePreview(serial).catch((error: unknown) => {
        console.error('[LivePreviewSection] failed to stop live preview: ', error);
      });
    }
    void writerRef.current?.close().catch(() => {});
    writerRef.current = null;
    decoderRef.current?.dispose();
    decoderRef.current = null;
    // Only clear the imperative canvas mount — never touch React-managed nodes.
    if (canvasMountRef.current) canvasMountRef.current.innerHTML = '';
    setHasCanvas(false);
    setConnectionState('idle');
  }, []);

  useEffect(() => () => teardown(), [teardown]);

  // Cancel any pending touch-move animation frame on unmount to avoid
  // delivering a move event after the component is gone.
  useEffect(
    () => () => {
      if (rafIdRef.current !== null) {
        cancelAnimationFrame(rafIdRef.current);
        rafIdRef.current = null;
      }
    },
    [],
  );

  const normalizedPointer = useCallback(
    (event: React.PointerEvent<HTMLElement>): { x: number; y: number } => {
      const target = event.currentTarget;
      const rect = target.getBoundingClientRect();
      const x = (event.clientX - rect.left) / rect.width;
      const y = (event.clientY - rect.top) / rect.height;
      return { x: Math.max(0, Math.min(1, x)), y: Math.max(0, Math.min(1, y)) };
    },
    [],
  );

  const sendTouch = useCallback(
    (action: 'down' | 'move' | 'up' | 'cancel', x: number, y: number) => {
      const serial = activeSerialRef.current;
      if (!serial) return;
      console.debug('[LivePreviewSection] touch event: ', { action, x, y, serial });
      void nativeClient.injectTouch(serial, { action, x, y }).catch((error: unknown) => {
        console.error('[LivePreviewSection] failed to inject touch: ', error);
      });
    },
    [],
  );

  /// Fire-and-forget a control command on the active serial. Logs errors but
  /// never throws — toolbar buttons are best-effort and must not crash the UI.
  const fireControl = useCallback(
    (
      label: string,
      fn: (serial: string) => Promise<void>,
    ): void => {
      const serial = activeSerialRef.current;
      if (!serial) return;
      console.debug(`[LivePreviewSection] toolbar: ${label} (serial=${serial})`);
      void fn(serial).catch((error: unknown) => {
        console.error(`[LivePreviewSection] toolbar ${label} failed: `, error);
      });
    },
    [],
  );

  const onToolbarBack = useCallback(() => fireControl('back', nativeClient.injectBack), [
    fireControl,
  ]);
  const onToolbarHome = useCallback(() => fireControl('home', nativeClient.injectHome), [
    fireControl,
  ]);
  const onToolbarRecent = useCallback(
    () => fireControl('app_switch', nativeClient.injectAppSwitch),
    [fireControl],
  );
  const onToolbarPower = useCallback(() => fireControl('power', nativeClient.injectPower), [
    fireControl,
  ]);
  const onToolbarVolumeUp = useCallback(
    () => fireControl('volume_up', nativeClient.injectVolumeUp),
    [fireControl],
  );
  const onToolbarVolumeDown = useCallback(
    () => fireControl('volume_down', nativeClient.injectVolumeDown),
    [fireControl],
  );
  const onToolbarScreenshot = useCallback(
    () => fireControl('screenshot', nativeClient.injectScreenshot),
    [fireControl],
  );
  const onToolbarRotate = useCallback(() => fireControl('rotate', nativeClient.rotateDevice), [
    fireControl,
  ]);
  const onToolbarScreenOn = useCallback(() => fireControl('screen_on', nativeClient.screenOn), [
    fireControl,
  ]);
  const onToolbarScreenOff = useCallback(() => fireControl('screen_off', nativeClient.screenOff), [
    fireControl,
  ]);

  // Flush a coalesced move event immediately via requestAnimationFrame.
  const flushPendingMove = useCallback(() => {
    rafIdRef.current = null;
    const pending = pendingMoveRef.current;
    if (pending) {
      pendingMoveRef.current = null;
      sendTouch('move', pending.x, pending.y);
    }
  }, [sendTouch]);

  const onPointerDown = useCallback(
    (event: React.PointerEvent<HTMLElement>) => {
      console.debug('[LivePreviewSection] pointer down event');
      event.currentTarget.setPointerCapture(event.pointerId);
      pointerActiveRef.current = true;
      // Cancel any pending move — down takes priority.
      if (rafIdRef.current !== null) {
        cancelAnimationFrame(rafIdRef.current);
        rafIdRef.current = null;
        pendingMoveRef.current = null;
      }
      const { x, y } = normalizedPointer(event);
      sendTouch('down', x, y);
    },
    [normalizedPointer, sendTouch],
  );

  const onPointerMove = useCallback(
    (event: React.PointerEvent<HTMLElement>) => {
      if (!pointerActiveRef.current) return;
      const { x, y } = normalizedPointer(event);
      // Coalesce: store the latest position and schedule a single flush
      // at the next animation frame. This collapses bursts of pointermove
      // events (fired per pixel) into at most one `move` invoke per frame.
      pendingMoveRef.current = { x, y };
      if (rafIdRef.current === null) {
        rafIdRef.current = requestAnimationFrame(flushPendingMove);
      }
    },
    [normalizedPointer, flushPendingMove],
  );

  const onPointerUp = useCallback(
    (event: React.PointerEvent<HTMLElement>) => {
      if (!pointerActiveRef.current) return;
      console.debug('[LivePreviewSection] pointer up event');
      pointerActiveRef.current = false;
      // Flush any pending move before sending `up` so the final position
      // is delivered in the correct order.
      if (rafIdRef.current !== null) {
        cancelAnimationFrame(rafIdRef.current);
        rafIdRef.current = null;
      }
      pendingMoveRef.current = null;
      try {
        event.currentTarget.releasePointerCapture(event.pointerId);
      } catch (error) {
        console.warn('[LivePreviewSection] pointer capture release failed: ', error);
      }
      const { x, y } = normalizedPointer(event);
      sendTouch('up', x, y);
    },
    [normalizedPointer, sendTouch],
  );

  /// Decode a base64 string into a `Uint8Array`.
  const decodeBase64 = useCallback((b64: string): Uint8Array => {
    const binary = atob(b64);
    const bytes = new Uint8Array(binary.length);
    for (let i = 0; i < binary.length; i++) bytes[i] = binary.charCodeAt(i);
    return bytes;
  }, []);

  const handleFrame = useCallback(
    (frame: { data: string }) => {
      if (!firstFrameSeenRef.current) {
        firstFrameSeenRef.current = true;
        console.debug('[LivePreviewSection] frame: first frame received, marking connected');
        setConnectionState('connected');
      }
      const buffer = decodeBase64(frame.data);
      const kind = buffer[0];
      const keyframe = buffer[1] === 1;
      const frameData = buffer.subarray(2);
      const writer = writerRef.current;
      if (!writer) return;
      void writer
        .write(
          kind === 0
            ? { type: 'configuration', data: frameData }
            : { type: 'data', keyframe, data: frameData },
        )
        .catch((error: unknown) => {
          console.error('[LivePreviewSection] failed to write frame to decoder: ', error);
        });
    },
    [decodeBase64],
  );

  const startPreview = useCallback(() => {
    if (!selectedSerial || !canvasMountRef.current) return;
    console.debug('[LivePreviewSection] starting preview for serial: ', selectedSerial);
    teardown();
    setConnectionState('connecting');
    setErrorMessage(null);

    const renderer = WebGLVideoFrameRenderer.isSupported
      ? new WebGLVideoFrameRenderer()
      : new BitmapVideoFrameRenderer();
    const element = renderer.canvas as HTMLCanvasElement;
    element.className = 'live-preview-video';
    // Only manipulate the imperative mount node, never a React-managed container.
    canvasMountRef.current.innerHTML = '';
    canvasMountRef.current.appendChild(element);
    setHasCanvas(true);

    const decoder = new WebCodecsVideoDecoder({ codec: ScrcpyVideoCodecId.H264, renderer });
    decoderRef.current = decoder;
    writerRef.current = decoder.writable.getWriter();

    activeSerialRef.current = selectedSerial;
    void nativeClient
      .startLivePreview(selectedSerial, handleFrame)
      .then(() => {
        console.debug('[LivePreviewSection] start_live_preview invoked, connecting: ', selectedSerial);
        setConnectionState('connecting');
        setErrorMessage(t('livePreviewConnecting'));
      })
      .catch((error: unknown) => {
        console.error('[LivePreviewSection] failed to start live preview: ', error);
        setConnectionState('error');
        setErrorMessage(error instanceof Error ? error.message : String(error));
        teardown();
      });
  }, [selectedSerial, t, teardown, handleFrame]);

  const stopPreview = useCallback(() => {
    console.debug('[LivePreviewSection] action: stop preview');
    teardown();
  }, [teardown]);

  // Auto-start the preview when `autoStart` is set (triggered by the
  // "preview" action in the Emulators section). The flag is consumed once.
  useEffect(() => {
    if (!autoStart) return;
    if (!selectedSerial || !canvasMountRef.current) {
      onAutoStartConsumed?.();
      return;
    }
    console.debug('[LivePreviewSection] autoStart triggered for: ', selectedSerial);
    startPreview();
    onAutoStartConsumed?.();
  }, [autoStart, selectedSerial, startPreview, onAutoStartConsumed]);

  const onDeviceChange = useCallback(
    (serial: string) => {
      console.debug('[LivePreviewSection] action: device changed: ', serial);
      setSelectedSerial(serial);
      if (connectionState !== 'idle') {
        teardown();
      }
    },
    [setSelectedSerial, connectionState, teardown],
  );

  const deviceOptions = useMemo(
    () => devices.map((device) => ({ value: device.serial, label: device.label })),
    [devices],
  );

  return (
    <CollapsibleSection
      className="stacked-section live-preview-section"
      title={
        <Space>
          <MobileOutlined className="section-title-icon section-title-icon-livepreview" />
          {t('livePreviewTitle')}
        </Space>
      }
      collapsed={collapsed}
      onToggle={onToggleCollapse}
      t={t}
    >
      <Typography.Paragraph className="live-preview-description">
        {t('livePreviewDescription')}
      </Typography.Paragraph>

      {!isSupported ? (
        <Typography.Text type="warning">{t('livePreviewUnsupportedBrowser')}</Typography.Text>
      ) : (
        <>
          <div className="live-preview-toolbar">
            <Space.Compact style={TOOLBAR_COMPACT_STYLE}>
              <Select
                className="live-preview-device-select"
                style={DEVICE_SELECT_STYLE}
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
            </Space.Compact>
            <Typography.Text type="secondary">
              {connectionState === 'connecting' && (errorMessage || t('livePreviewConnecting'))}
              {connectionState === 'connected' && t('livePreviewConnected')}
              {connectionState === 'idle' && t('livePreviewDisconnected')}
              {connectionState === 'error' && (errorMessage || t('livePreviewError'))}
            </Typography.Text>
          </div>

          {connectionState === 'connected' && (
            <div className="live-preview-controls">
              <Tooltip title={t('livePreviewBtnBack')}>
                <button className="live-preview-ctrl-btn" onClick={onToolbarBack} type="button">
                  <ArrowLeftOutlined />
                </button>
              </Tooltip>
              <Tooltip title={t('livePreviewBtnHome')}>
                <button className="live-preview-ctrl-btn" onClick={onToolbarHome} type="button">
                  <HomeOutlined />
                </button>
              </Tooltip>
              <Tooltip title={t('livePreviewBtnRecent')}>
                <button className="live-preview-ctrl-btn" onClick={onToolbarRecent} type="button">
                  <UnorderedListOutlined />
                </button>
              </Tooltip>
              <Tooltip title={t('livePreviewBtnPower')}>
                <button className="live-preview-ctrl-btn" onClick={onToolbarPower} type="button">
                  <PoweroffOutlined />
                </button>
              </Tooltip>
              <Tooltip title={t('livePreviewBtnVolumeUp')}>
                <button className="live-preview-ctrl-btn" onClick={onToolbarVolumeUp} type="button">
                  <CaretUpOutlined />
                </button>
              </Tooltip>
              <Tooltip title={t('livePreviewBtnVolumeDown')}>
                <button className="live-preview-ctrl-btn" onClick={onToolbarVolumeDown} type="button">
                  <CaretDownOutlined />
                </button>
              </Tooltip>
              <Tooltip title={t('livePreviewBtnScreenshot')}>
                <button className="live-preview-ctrl-btn" onClick={onToolbarScreenshot} type="button">
                  <CameraOutlined />
                </button>
              </Tooltip>
              <Tooltip title={t('livePreviewBtnRotate')}>
                <button className="live-preview-ctrl-btn" onClick={onToolbarRotate} type="button">
                  <ReloadOutlined />
                </button>
              </Tooltip>
              <Tooltip title={t('livePreviewBtnScreenOn')}>
                <button className="live-preview-ctrl-btn" onClick={onToolbarScreenOn} type="button">
                  <DesktopOutlined />
                </button>
              </Tooltip>
              <Tooltip title={t('livePreviewBtnScreenOff')}>
                <button
                  className="live-preview-ctrl-btn"
                  onClick={onToolbarScreenOff}
                  type="button"
                >
                  <MobileOutlined />
                </button>
              </Tooltip>
            </div>
          )}

          <div className="live-preview-stage" ref={stageRef}>
            <div
              className="live-preview-canvas-mount"
              ref={canvasMountRef}
              onPointerDown={onPointerDown}
              onPointerMove={onPointerMove}
              onPointerUp={onPointerUp}
              onPointerCancel={onPointerUp}
            />
            {!hasCanvas && connectionState !== 'connected' && (
              <div className="live-preview-empty">
                <Typography.Text type="secondary">
                  {devices.length === 0 ? t('livePreviewNoDevices') : t('livePreviewSelectDevice')}
                </Typography.Text>
              </div>
            )}
          </div>

          {connectionState === 'connected' && (
            <Typography.Paragraph className="live-preview-hint" type="secondary">
              {t('livePreviewControlHint')}
            </Typography.Paragraph>
          )}
        </>
      )}
    </CollapsibleSection>
  );
}

/** Builds the Live Preview device list from active ADB sessions, deduplicated by serial. */
export function buildLivePreviewDevices(activeSessions: ActiveSession[]): LivePreviewDevice[] {
  const seen = new Set<string>();
  const devices: LivePreviewDevice[] = [];
  for (const session of activeSessions) {
    if (!session.serial || session.online === false || seen.has(session.serial)) continue;
    seen.add(session.serial);
    devices.push({ serial: session.serial, label: `${session.label} (${session.serial})` });
  }
  return devices;
}
