/**
 * `useLivePreview` — scrcpy live-preview session logic.
 *
 * Owns the WebCodecs decoder pipeline, the imperative canvas mount, the
 * native binary channel (`start_live_preview`), and all input injection
 * (touch pointer events + hardware-button commands). The component only
 * renders markup; every side effect lives here.
 */

import { ScrcpyVideoCodecId } from '@yume-chan/scrcpy';
import {
  BitmapVideoFrameRenderer,
  WebCodecsVideoDecoder,
  WebGLVideoFrameRenderer,
} from '@yume-chan/scrcpy-decoder-webcodecs';
import type React from 'react';
import { useCallback, useEffect, useRef, useState } from 'react';
import { nativeClient } from '../nativeClient.js';
import { debugLog } from '../utils/debugLog.js';

export type LivePreviewConnectionState = 'idle' | 'connecting' | 'connected' | 'error';

/** Hardware-button actions exposed to the preview toolbar strip. */
export interface LivePreviewActions {
  back: () => void;
  home: () => void;
  recent: () => void;
  power: () => void;
  volumeUp: () => void;
  volumeDown: () => void;
  screenshot: () => void;
  rotate: () => void;
  screenOn: () => void;
  screenOff: () => void;
}

/** Pointer handlers for the canvas mount element. */
export interface LivePreviewPointerHandlers {
  onPointerDown: (event: React.PointerEvent<HTMLElement>) => void;
  onPointerMove: (event: React.PointerEvent<HTMLElement>) => void;
  onPointerUp: (event: React.PointerEvent<HTMLElement>) => void;
}

/**
 * Props for the {@link useLivePreview} hook.
 */
export interface UseLivePreviewArgs {
  /** Translation function for the active locale. */
  t: (key: string) => string;
  /** Serial of the device to preview. */
  selectedSerial: string | null;
  /** Setter for the selected device serial. */
  setSelectedSerial: (serial: string | null) => void;
  /** When true, auto-starts the preview for `selectedSerial` immediately. */
  autoStart?: boolean;
  /** Called after an auto-start has been triggered (clears the flag). */
  onAutoStartConsumed?: () => void;
}

/**
 * Return value of {@link useLivePreview}.
 */
export interface LivePreviewSession {
  /** Mount point for the decoder canvas — attach to a div via `ref`. */
  canvasMountRef: React.RefObject<HTMLDivElement | null>;
  /** Current connection lifecycle state. */
  connectionState: LivePreviewConnectionState;
  /** Last connection error, if any. */
  errorMessage: string | null;
  /** Whether a decoder canvas is currently mounted. */
  hasCanvas: boolean;
  /** True unless the preview is connected (hardware buttons disabled). */
  controlsDisabled: boolean;
  /** Start streaming the selected device. */
  startPreview: () => void;
  /** Stop streaming. */
  stopPreview: () => void;
  /** Switch the target device serial (tears down any active stream). */
  onDeviceChange: (serial: string) => void;
  /** Hardware-button commands bound to the active serial. */
  actions: LivePreviewActions;
  /** Pointer handlers for the canvas mount element. */
  pointerHandlers: LivePreviewPointerHandlers;
}

/**
 * Hook implementing the scrcpy live-preview session.
 *
 * @param args - The {@link UseLivePreviewArgs} for the hook.
 * @returns The {@link LivePreviewSession} bundle.
 */
export function useLivePreview({
  t,
  selectedSerial,
  setSelectedSerial,
  autoStart,
  onAutoStartConsumed,
}: UseLivePreviewArgs): LivePreviewSession {
  const canvasMountRef = useRef<HTMLDivElement | null>(null);
  /// Serial of the currently active preview session — `null` when idle.
  const activeSerialRef = useRef<string | null>(null);
  /// Tracks whether we've already marked the preview as "connected" after the
  /// first frame, so we don't log/spam on every subsequent frame. Using a ref
  /// (not state) avoids stale-closure issues in the `handleFrame` callback.
  const firstFrameSeenRef = useRef(false);
  /// Monotonic token identifying the latest `startPreview` call. `teardown`
  /// and every new start bump it, so a pending `startLivePreview` promise
  /// resolving after the user pressed Stop (or started another preview) can
  /// detect it is stale and skip touching state. Without this, a slow start
  /// that resolves after Stop would resurrect the 'connecting' state, and a
  /// late rejection would tear down the *new* session.
  const startGenerationRef = useRef(0);
  const decoderRef = useRef<WebCodecsVideoDecoder | null>(null);
  const writerRef = useRef<ReturnType<WebCodecsVideoDecoder['writable']['getWriter']> | null>(
    null,
  );
  const pointerActiveRef = useRef(false);
  // Coalescing for touch `move` events: pointermove fires per pixel of
  // movement, which would flood the IPC channel. We batch moves and flush
  // at most one per animation frame (≈16ms). `down`/`up`/`cancel` are never
  // coalesced — they must be delivered immediately to start/end a gesture.
  const pendingMoveRef = useRef<{ x: number; y: number } | null>(null);
  const rafIdRef = useRef<number | null>(null);

  const [connectionState, setConnectionState] = useState<LivePreviewConnectionState>('idle');
  const [errorMessage, setErrorMessage] = useState<string | null>(null);
  const [hasCanvas, setHasCanvas] = useState(false);

  const teardown = useCallback(() => {
    const serial = activeSerialRef.current;
    debugLog('[useLivePreview] teardown: stopping preview', { serial });
    // Invalidate any pending startLivePreview promise (see startGenerationRef).
    startGenerationRef.current += 1;
    activeSerialRef.current = null;
    firstFrameSeenRef.current = false;
    if (serial) {
      void nativeClient.stopLivePreview(serial).catch((error: unknown) => {
        console.error('[useLivePreview] failed to stop live preview: ', error);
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
      void nativeClient.injectTouch(serial, { action, x, y }).catch((error: unknown) => {
        console.error('[useLivePreview] failed to inject touch: ', error);
      });
    },
    [],
  );

  /// Fire-and-forget a control command on the active serial. Logs errors but
  /// never throws — toolbar buttons are best-effort and must not crash the UI.
  const fireControl = useCallback(
    (label: string, fn: (serial: string) => Promise<void>): void => {
      const serial = activeSerialRef.current;
      if (!serial) return;
      debugLog(`[useLivePreview] toolbar: ${label} (serial=${serial})`);
      void fn(serial).catch((error: unknown) => {
        console.error(`[useLivePreview] toolbar ${label} failed: `, error);
      });
    },
    [],
  );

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
      debugLog('[useLivePreview] pointer down event');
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
      debugLog('[useLivePreview] pointer up event');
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
        console.warn('[useLivePreview] pointer capture release failed: ', error);
      }
      const { x, y } = normalizedPointer(event);
      sendTouch('up', x, y);
    },
    [normalizedPointer, sendTouch],
  );

  /// Handle a raw binary frame pushed over the native Tauri Channel.
  /// Payload layout: `[kind, keyframe, ...annexB]` (kind 0 = config, 1 = data).
  const handleFrame = useCallback(
    (data: ArrayBuffer | Uint8Array | number[]) => {
      if (!firstFrameSeenRef.current) {
        firstFrameSeenRef.current = true;
        debugLog('[useLivePreview] frame: first frame received, marking connected');
        setConnectionState('connected');
      }
      const buffer =
        data instanceof Uint8Array
          ? data
          : data instanceof ArrayBuffer
            ? new Uint8Array(data)
            : Uint8Array.from(data);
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
          console.error('[useLivePreview] failed to write frame to decoder: ', error);
        });
    },
    [],
  );

  const startPreview = useCallback(() => {
    if (!selectedSerial || !canvasMountRef.current) return;
    debugLog('[useLivePreview] starting preview for serial: ', selectedSerial);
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
    const generation = startGenerationRef.current;
    void nativeClient
      .startLivePreview(selectedSerial, handleFrame)
      .then(() => {
        if (startGenerationRef.current !== generation) return; // superseded
        debugLog('[useLivePreview] start_live_preview invoked, connecting: ', selectedSerial);
        setConnectionState('connecting');
        setErrorMessage(t('livePreviewConnecting'));
      })
      .catch((error: unknown) => {
        console.error('[useLivePreview] failed to start live preview: ', error);
        if (startGenerationRef.current !== generation) return; // superseded
        // Tear down first — teardown resets state to 'idle', so the error
        // state must be applied after it, otherwise the failure would render
        // as 'idle' with a stale errorMessage.
        teardown();
        setConnectionState('error');
        setErrorMessage(error instanceof Error ? error.message : String(error));
      });
  }, [selectedSerial, t, teardown, handleFrame]);

  const stopPreview = useCallback(() => {
    debugLog('[useLivePreview] action: stop preview');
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
    debugLog('[useLivePreview] autoStart triggered for: ', selectedSerial);
    startPreview();
    onAutoStartConsumed?.();
  }, [autoStart, selectedSerial, startPreview, onAutoStartConsumed]);

  const onDeviceChange = useCallback(
    (serial: string) => {
      debugLog('[useLivePreview] action: device changed: ', serial);
      setSelectedSerial(serial);
      if (connectionState !== 'idle') {
        teardown();
      }
    },
    [setSelectedSerial, connectionState, teardown],
  );

  const actions: LivePreviewActions = {
    back: useCallback(() => fireControl('back', nativeClient.injectBack), [fireControl]),
    home: useCallback(() => fireControl('home', nativeClient.injectHome), [fireControl]),
    recent: useCallback(() => fireControl('app_switch', nativeClient.injectAppSwitch), [
      fireControl,
    ]),
    power: useCallback(() => fireControl('power', nativeClient.injectPower), [fireControl]),
    volumeUp: useCallback(() => fireControl('volume_up', nativeClient.injectVolumeUp), [
      fireControl,
    ]),
    volumeDown: useCallback(() => fireControl('volume_down', nativeClient.injectVolumeDown), [
      fireControl,
    ]),
    screenshot: useCallback(() => fireControl('screenshot', nativeClient.injectScreenshot), [
      fireControl,
    ]),
    rotate: useCallback(() => fireControl('rotate', nativeClient.rotateDevice), [fireControl]),
    screenOn: useCallback(() => fireControl('screen_on', nativeClient.screenOn), [fireControl]),
    screenOff: useCallback(() => fireControl('screen_off', nativeClient.screenOff), [
      fireControl,
    ]),
  };

  return {
    canvasMountRef,
    connectionState,
    errorMessage,
    hasCanvas,
    controlsDisabled: connectionState !== 'connected',
    startPreview,
    stopPreview,
    onDeviceChange,
    actions,
    pointerHandlers: { onPointerDown, onPointerMove, onPointerUp },
  };
}
