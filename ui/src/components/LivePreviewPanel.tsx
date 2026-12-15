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
import { memo, useCallback, useEffect } from 'react';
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
      videoSize,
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

    // Keyboard shortcuts for the hardware dock — active only for the
    // visible tab of a connected stream, never inside editable fields.
    // Ctrl+Shift (⌘⇧ on macOS) letter combos mirror the dock buttons; the
    // exact chord is spelled out in each button's tooltip.
    useEffect(() => {
      if (!active || connectionState !== 'connected') return undefined;
      const onKeyDown = (event: KeyboardEvent) => {
        const target = event.target as HTMLElement | null;
        if (
          target &&
          (target.tagName === 'INPUT' ||
            target.tagName === 'TEXTAREA' ||
            target.isContentEditable)
        ) {
          return;
        }
        const mod = event.ctrlKey || event.metaKey;
        if (!mod || !event.shiftKey || event.altKey) return;
        const key = event.key.toUpperCase();
        const fire: Record<string, (() => void) | undefined> = {
          B: actions.back,
          H: actions.home,
          T: actions.recent,
          P: actions.power,
          R: actions.rotate,
          S: actions.screenshot,
          '_': actions.volumeDown,
          '+': actions.volumeUp,
        };
        const action = fire[key];
        if (action) {
          event.preventDefault();
          action();
        }
      };
      window.addEventListener('keydown', onKeyDown);
      return () => window.removeEventListener('keydown', onKeyDown);
    }, [active, connectionState, actions]);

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

    // Clean tab: a live status dot, the device label and the close button —
    // the connection status text and stream start/stop no longer crowd the
    // strip (start/stop lives in the dock's overflow menu).
    const tab = (
      <div
        role="tab"
        aria-selected={active}
        tabIndex={0}
        className={`live-preview-tab${active ? ' is-active' : ''}`}
        title={`${label} — ${statusText}`}
        onClick={handleActivate}
        onKeyDown={handleTabKeyDown}
      >
        <span
          className={`live-preview-tab-dot${streaming ? ' is-live' : ''}`}
          aria-hidden="true"
        />
        <span className="live-preview-tab-label">{label}</span>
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
            {connectionState === 'connected' && videoSize ? (
              <div className="live-preview-hud" aria-hidden="true">
                {videoSize.width}×{videoSize.height} • {t('livePreviewTouchReady')}
              </div>
            ) : null}
            <StreamQualityWidget
              t={t}
              options={streamOptions}
              applying={streamOptionsApplying}
              onApply={applyStreamOptions}
            />
            {/* The dock stays mounted in every session state: connected it
                drives the device, idle/error it still offers Start from the
                overflow menu — without it a stopped stream would be
                unreachable short of closing the tab. */}
            <HardwareControls
              t={t}
              actions={actions}
              disabled={controlsDisabled}
              busyKey={controlInFlight}
              streaming={streaming}
              onStartPreview={startPreview}
              onStopPreview={stopPreview}
            />
          </div>
        </div>
      </>
    );
  },
);
