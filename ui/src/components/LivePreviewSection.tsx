/**
 * Live Preview section component for the admin UI.
 *
 * Streams a live screen mirror of a connected Android device using the
 * scrcpy protocol: the server pushes/starts the scrcpy server on-device and
 * relays raw H.264 packets over a dedicated WebSocket (`/live-preview`); this
 * component decodes them in the browser via the WebCodecs API
 * (`@yume-chan/scrcpy-decoder-webcodecs`) and renders them to a canvas.
 * Click/drag on the canvas sends touch input back to the device.
 */

import { MobileOutlined, PlayCircleOutlined, StopOutlined } from '@ant-design/icons';
import { ScrcpyVideoCodecId } from '@yume-chan/scrcpy';
import {
  BitmapVideoFrameRenderer,
  WebCodecsVideoDecoder,
  WebGLVideoFrameRenderer,
} from '@yume-chan/scrcpy-decoder-webcodecs';
import { Select, Space, Typography } from 'antd';
import type React from 'react';
import { useCallback, useEffect, useRef, useState } from 'react';
import type { ActiveSession } from '../types.js';
import { AppButton } from './AppButton.js';
import { CollapsibleSection } from './CollapsibleSection.js';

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
}: LivePreviewSectionProps): React.ReactElement {
  const stageRef = useRef<HTMLDivElement | null>(null);
  const canvasMountRef = useRef<HTMLDivElement | null>(null);
  const wsRef = useRef<WebSocket | null>(null);
  const decoderRef = useRef<WebCodecsVideoDecoder | null>(null);
  const writerRef = useRef<ReturnType<WebCodecsVideoDecoder['writable']['getWriter']> | null>(null);
  const pointerActiveRef = useRef(false);

  const [connectionState, setConnectionState] = useState<ConnectionState>('idle');
  const [errorMessage, setErrorMessage] = useState<string | null>(null);
  const [hasCanvas, setHasCanvas] = useState(false);

  const isSupported = typeof globalThis.VideoDecoder !== 'undefined';

  const teardown = useCallback(() => {
    wsRef.current?.close();
    wsRef.current = null;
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
      const ws = wsRef.current;
      if (!ws || ws.readyState !== WebSocket.OPEN) return;
      ws.send(JSON.stringify({ type: 'touch', action, x, y }));
    },
    [],
  );

  const onPointerDown = useCallback(
    (event: React.PointerEvent<HTMLElement>) => {
      event.currentTarget.setPointerCapture(event.pointerId);
      pointerActiveRef.current = true;
      const { x, y } = normalizedPointer(event);
      sendTouch('down', x, y);
    },
    [normalizedPointer, sendTouch],
  );

  const onPointerMove = useCallback(
    (event: React.PointerEvent<HTMLElement>) => {
      if (!pointerActiveRef.current) return;
      const { x, y } = normalizedPointer(event);
      sendTouch('move', x, y);
    },
    [normalizedPointer, sendTouch],
  );

  const onPointerUp = useCallback(
    (event: React.PointerEvent<HTMLElement>) => {
      if (!pointerActiveRef.current) return;
      pointerActiveRef.current = false;
      try {
        event.currentTarget.releasePointerCapture(event.pointerId);
      } catch {
        // pointer capture may already be released
      }
      const { x, y } = normalizedPointer(event);
      sendTouch('up', x, y);
    },
    [normalizedPointer, sendTouch],
  );

  const handleTextMessage = useCallback(
    (data: string) => {
      try {
        const message = JSON.parse(data) as { type: string; message?: string };
        if (message.type === 'error') {
          setConnectionState('error');
          setErrorMessage(message.message || t('livePreviewError'));
        } else if (message.type === 'status') {
          setConnectionState('connecting');
          setErrorMessage(message.message || null);
        } else if (message.type === 'closed') {
          teardown();
        }
      } catch {
        // ignore malformed control messages
      }
    },
    [t, teardown],
  );

  const handleBinaryMessage = useCallback(
    (data: ArrayBuffer) => {
      if (connectionState !== 'connected') setConnectionState('connected');
      const buffer = new Uint8Array(data);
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
        .catch(() => {
          /* decoder may have been disposed mid-flight */
        });
    },
    [connectionState],
  );

  const startPreview = useCallback(() => {
    if (!selectedSerial || !canvasMountRef.current) return;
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

    const protocol = window.location.protocol === 'https:' ? 'wss:' : 'ws:';
    const ws = new WebSocket(
      `${protocol}//${window.location.host}/live-preview?serial=${encodeURIComponent(selectedSerial)}`,
    );
    ws.binaryType = 'arraybuffer';
    wsRef.current = ws;

    ws.onopen = () => {
      setConnectionState('connecting');
      setErrorMessage(t('livePreviewConnecting'));
    };

    ws.onmessage = (event) => {
      if (typeof event.data === 'string') {
        handleTextMessage(event.data);
        return;
      }
      handleBinaryMessage(event.data as ArrayBuffer);
    };

    ws.onerror = () => {
      setConnectionState('error');
      setErrorMessage(t('livePreviewError'));
      teardown();
    };

    ws.onclose = () => {
      if (wsRef.current === ws) setConnectionState('idle');
    };
  }, [selectedSerial, t, teardown, handleTextMessage, handleBinaryMessage]);

  const stopPreview = useCallback(() => {
    teardown();
  }, [teardown]);

  const onDeviceChange = useCallback(
    (serial: string) => {
      setSelectedSerial(serial);
      if (connectionState !== 'idle') {
        teardown();
      }
    },
    [setSelectedSerial, connectionState, teardown],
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
            <Space.Compact style={{ flex: 1, minWidth: 240 }}>
              <Select
                className="live-preview-device-select"
                style={{ flex: 1 }}
                placeholder={
                  devices.length > 0
                    ? `${t('livePreviewSelectDevice')} (${devices.length} ${t('livePreviewDevicesAvailable')})`
                    : t('livePreviewSelectDevice')
                }
                value={selectedSerial || undefined}
                onChange={onDeviceChange}
                options={devices.map((device) => ({ value: device.serial, label: device.label }))}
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
// biome-ignore lint/style/useComponentExportOnlyModules: pure helper function, not a component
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
