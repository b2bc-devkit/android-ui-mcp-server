/**
 * `LivePreviewPanel` — one open device preview: a tab in the section's tab
 * strip (rendered through a React portal so the strip can live outside the
 * panel subtree) plus a tabpanel body holding the decoder stage and the
 * hardware controls.
 *
 * Each panel owns an independent {@link useLivePreview} instance (its own
 * decoder, canvas, and backend channel). Inactive panels stay mounted —
 * only hidden via CSS — so switching tabs never tears down the scrcpy
 * session; closing a tab unmounts the hook, which stops the stream.
 */
import type React from 'react';
import { memo, useCallback } from 'react';
import { createPortal } from 'react-dom';
import { useLivePreview } from '../hooks/useLivePreview.js';
import type { ScrcpyStartupStatus } from '../types.js';
import { HardwareControls } from './HardwareControls.js';
import { LivePreviewStartupOverlay } from './LivePreviewStartupOverlay.js';
import { StreamQualityWidget } from './StreamQualityWidget.js';
import { Codicon, EmptyText, IconButton } from './ui/index.js';

/**
 * Props for the {@link LivePreviewPanel} component.
 */
export interface LivePreviewPanelProps {
  /** Translation function for the active locale. */
  t: (key: string) => string;
  /** Serial of the device to preview. */
  serial: string;
  /** Human-readable device label shown in the tab. */
  label: string;
  /** Whether this panel's tab is currently the active one. */
  active: boolean;
  /** Tab-strip DOM node the tab portals into (`null` on the first pass). */
  tabStrip: HTMLElement | null;
  /** Backend-reported startup progress — drives the centered overlay while
   * the preview is being established (e.g. a still-booting emulator). */
  startup?: ScrcpyStartupStatus;
  /** Called when the user activates this panel's tab. */
  onActivate: (serial: string) => void;
  /** Called when the user closes the tab (removes it from the strip). */
  onClose: (serial: string) => void;
}

/**
 * Renders one live-preview tab + tabpanel: the tab carries the device label,
 * connection status and the start/stop/close actions; the body carries the
 * video stage, the stream-quality widget, and the hardware strip.
 *
 * @param props - The {@link LivePreviewPanelProps} for the component.
 * @returns The live preview tab/panel elements.
 */
export const LivePreviewPanel = memo(
  ({
    t,
    serial,
    label,
    active,
    tabStrip,
    startup,
    onActivate,
    onClose,
  }: LivePreviewPanelProps): React.ReactElement => {
    const {
      canvasMountRef,
      connectionState,
      errorMessage,
      hasCanvas,
      controlsDisabled,
      controlInFlight,
      streamOptions,
      streamOptionsApplying,
      applyStreamOptions,
      startPreview,
      stopPreview,
      actions,
      pointerHandlers,
    } = useLivePreview({ t, serial, active });

    const streaming = connectionState === 'connected' || connectionState === 'connecting';

    const statusText =
      connectionState === 'connecting'
        ? errorMessage || t('livePreviewConnecting')
        : connectionState === 'connected'
          ? t('livePreviewConnected')
          : connectionState === 'idle'
            ? t('livePreviewDisconnected')
            : errorMessage || t('livePreviewError');

    const handleClose = useCallback(() => onClose(serial), [onClose, serial]);
    const handleActivate = useCallback(() => onActivate(serial), [onActivate, serial]);
    const handleTabKeyDown = useCallback(
      (event: React.KeyboardEvent<HTMLDivElement>) => {
        if (event.key === 'Enter' || event.key === ' ') {
          event.preventDefault();
          onActivate(serial);
        }
      },
      [onActivate, serial],
    );

    const tab = (
      <div
        role="tab"
        aria-selected={active}
        tabIndex={0}
        className={`live-preview-tab${active ? ' is-active' : ''}`}
        title={label}
        onClick={handleActivate}
        onKeyDown={handleTabKeyDown}
      >
        <Codicon name="device-mobile" />
        <span className="live-preview-tab-label">{label}</span>
        <span className="live-preview-tab-status">{statusText}</span>
        {streaming ? (
          <IconButton
            tone="danger"
            icon={<Codicon name="debug-stop" />}
            onClick={stopPreview}
            title={t('livePreviewStop')}
          />
        ) : (
          <IconButton
            tone="success"
            icon={<Codicon name="play-circle" />}
            onClick={startPreview}
            title={t('livePreviewStart')}
          />
        )}
        <IconButton
          icon={<Codicon name="close" />}
          onClick={handleClose}
          title={t('livePreviewClose')}
        />
      </div>
    );

    return (
      <>
        {tabStrip ? createPortal(tab, tabStrip, serial) : null}
        <div
          className={`live-preview-panel${active ? '' : ' is-inactive'}`}
          data-serial={serial}
          role="tabpanel"
          aria-hidden={!active}
        >
          <div className="live-preview-stage">
            <div
              className="live-preview-canvas-mount"
              ref={canvasMountRef}
              onPointerDown={pointerHandlers.onPointerDown}
              onPointerMove={pointerHandlers.onPointerMove}
              onPointerUp={pointerHandlers.onPointerUp}
              onPointerCancel={pointerHandlers.onPointerUp}
            />
            {!hasCanvas &&
              connectionState !== 'connected' &&
              (connectionState === 'connecting' || startup != null ? (
                <LivePreviewStartupOverlay
                  t={t}
                  startup={startup}
                  failed={connectionState === 'error'}
                  errorMessage={errorMessage ?? undefined}
                />
              ) : (
                <div className="live-preview-empty">
                  <EmptyText>{statusText}</EmptyText>
                </div>
              ))}
            <StreamQualityWidget
              t={t}
              options={streamOptions}
              applying={streamOptionsApplying}
              onApply={applyStreamOptions}
            />
          </div>

          <HardwareControls
            t={t}
            actions={actions}
            disabled={controlsDisabled}
            busyKey={controlInFlight}
          />
        </div>
      </>
    );
  },
);
