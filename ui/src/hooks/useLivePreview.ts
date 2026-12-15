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
import {
  DEFAULT_LIVE_PREVIEW_OPTIONS,
  nativeClient,
  type LivePreviewStreamOptions,
} from '../nativeClient.js';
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

/// Position (create/move/remove) the touch indicator dot inside the canvas
/// mount. `down` spawns it under the pointer, `move` drags it, `up` fades it
/// out and drops the ref. Position is written via `transform`, so the CSS
/// `scale`/`opacity` animation can run on the same element.
///
/// Module-level because the DOM mutations must live outside hook callbacks
/// (react/immutability lint treats hook-held values as immutable).
function updateTouchDotElement(
  mount: HTMLDivElement | null,
  dotRef: { current: HTMLDivElement | null },
  event: React.PointerEvent<HTMLElement>,
  phase: 'down' | 'move' | 'up',
  visible: boolean,
): void {
  if (!mount) return;
  let dot = dotRef.current;
  if (phase === 'down') {
    // Touches landing on the letterbox bars get no indicator — they don't
    // correspond to a video position.
    if (!visible) return;
    dot?.remove();
    dot = document.createElement('div');
    dot.className = 'live-preview-touch-dot';
    mount.appendChild(dot);
    dotRef.current = dot;
  }
  if (!dot) return;
  // Dragging off the drawn frame hides the indicator until the pointer
  // re-enters the video area.
  dot.style.display = visible ? '' : 'none';
  if (visible) {
    const rect = mount.getBoundingClientRect();
    dot.style.transform = `translate(${event.clientX - rect.left}px, ${
      event.clientY - rect.top
    }px) translate(-50%, -50%)`;
  }
  if (phase === 'up') {
    const stale = dot;
    stale.classList.add('is-up');
    window.setTimeout(() => stale.remove(), 350);
    dotRef.current = null;
  }
}

/// True when the pointer lands inside the drawn video frame. The canvas
/// element hugs the decoded image exactly (intrinsic-ratio sizing inside
/// the flex-centered mount), so its own rect is the video rect — anything
/// outside it is stage background and must not show a touch indicator.
function pointerInsideVideo(
  canvas: HTMLCanvasElement | null,
  clientX: number,
  clientY: number,
): boolean {
  if (!canvas) return true;
  const rect = canvas.getBoundingClientRect();
  if (rect.width <= 0 || rect.height <= 0) return true;
  return (
    clientX >= rect.left &&
    clientX <= rect.right &&
    clientY >= rect.top &&
    clientY <= rect.bottom
  );
}

/**
 * Props for the {@link useLivePreview} hook.
 */
export interface UseLivePreviewArgs {
  /** Translation function for the active locale. */
  t: (key: string) => string;
  /** Serial of the device this preview streams — fixed for the hook's
   *  lifetime (one hook instance per preview panel). */
  serial: string;
  /** Whether this preview's tab is currently visible. Hidden panels keep
   *  the scrcpy session and channel alive but skip video decoding — decode
   *  work for an invisible canvas is pure waste. */
  active: boolean;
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
  /** Key of the hardware-button action currently in flight, if any. */
  controlInFlight: string | null;
  /** Effective stream-quality options for the bound device, once loaded. */
  streamOptions: LivePreviewStreamOptions | null;
  /** True while an options change is being applied (stream restarting). */
  streamOptionsApplying: boolean;
  /** Apply new stream-quality options for the bound device. */
  applyStreamOptions: (options: LivePreviewStreamOptions) => void;
  /** Start streaming the bound device. */
  startPreview: () => void;
  /** Stop streaming. */
  stopPreview: () => void;
  /** Hardware-button commands bound to the active serial. */
  actions: LivePreviewActions;
  /** Pointer handlers for the canvas mount element. */
  pointerHandlers: LivePreviewPointerHandlers;
  /** Decoded video dimensions once known — shown in the stage HUD. */
  videoSize: { width: number; height: number } | null;
}

/**
 * Hook implementing the scrcpy live-preview session.
 *
 * @param args - The {@link UseLivePreviewArgs} for the hook.
 * @returns The {@link LivePreviewSession} bundle.
 */
export function useLivePreview({ t, serial, active }: UseLivePreviewArgs): LivePreviewSession {
  const canvasMountRef = useRef<HTMLDivElement | null>(null);
  /// True while this hook owns (or is starting) a backend preview session —
  /// teardown only calls `stop_live_preview` when a start was issued.
  const startedRef = useRef(false);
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
  /// Monotonic token identifying the newest frame channel created by
  /// `startPreview`. Every `startLivePreview` invoke gets its own Tauri
  /// `Channel`, yet all channels feed the same `handleFrame` — without this
  /// guard an end-of-stream marker (or trailing frames) from a superseded
  /// channel would tear down the decoder the newer invoke just created.
  const channelGenerationRef = useRef(0);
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
  /// The decoder's canvas element — its `width`/`height` attributes carry
  /// the intrinsic video size used to letterbox-correct touch coordinates.
  const canvasElementRef = useRef<HTMLCanvasElement | null>(null);

  const [connectionState, setConnectionState] = useState<LivePreviewConnectionState>('idle');
  const [errorMessage, setErrorMessage] = useState<string | null>(null);
  const [hasCanvas, setHasCanvas] = useState(false);
  /// Key of the hardware-button action currently in flight — the strip
  /// disables every button and shows a spinner on the busy one. `rotate`
  /// is the slowest (backend stops+restarts the scrcpy session, ~2 s), so
  /// without this a second click races the restart.
  const [controlInFlight, setControlInFlight] = useState<string | null>(null);
  /// Stream-quality options for the selected device — `null` until the
  /// backend responds (widget stays disabled till then).
  const [streamOptions, setStreamOptions] = useState<LivePreviewStreamOptions | null>(null);
  /// While an options change is being applied the session restarts — the
  /// widget and the hardware strip stay disabled so no command races it.
  const [streamOptionsApplying, setStreamOptionsApplying] = useState(false);
  /// Intrinsic video size once the decoder learns it — the canvas element
  /// fills the stage with `object-fit: contain`, so the drawn frame is
  /// letterboxed. Touch mapping needs the real frame size to undo the
  /// letterbox offset.
  const [videoSize, setVideoSize] = useState<{ width: number; height: number } | null>(null);
  /// Imperative indicator element shown at the injected pointer position
  /// while the stream's `show_touches` option is enabled. scrcpy's own
  /// `show_touches` only renders indicators for *physical* touches on the
  /// device — clicks injected through the control channel never produce
  /// one — so the visual feedback is drawn here instead. Manipulated
  /// imperatively (no React state) because it updates at pointer-move
  /// frequency.
  const touchDotRef = useRef<HTMLDivElement | null>(null);
  /// Mirror of the `active` prop for the frame callback — data frames are
  /// dropped while the tab is hidden so the decoder does no work for an
  /// invisible canvas. Kept as a ref because `handleFrame` must read the
  /// latest value without re-subscribing the channel.
  const activeRef = useRef(active);
  /// Set when a hidden panel becomes visible again: WebCodecs cannot
  /// resume mid-stream on a P/B-frame, so decoding restarts at the next
  /// keyframe boundary (same requirement as the initial connect).
  const awaitingKeyframeRef = useRef(false);

  useEffect(() => {
    if (active && !activeRef.current) {
      awaitingKeyframeRef.current = true;
      // Ask the encoder for a fresh IDR — on a static screen the next
      // natural keyframe could be minutes away, leaving a black canvas.
      if (startedRef.current) {
        void nativeClient.requestKeyframe(serial).catch((error: unknown) => {
          console.warn('[useLivePreview] request keyframe failed: ', error);
        });
      }
    }
    activeRef.current = active;
  }, [active, serial]);

  // Load the stored stream options for the bound device.
  // Falls back to the backend defaults when the query fails so the widget
  // still opens with sane values.
  useEffect(() => {
    setStreamOptions(null);
    if (!serial) return;
    let cancelled = false;
    nativeClient
      .getLivePreviewOptions(serial)
      .then((opts) => {
        if (!cancelled) setStreamOptions(opts);
      })
      .catch((error: unknown) => {
        console.error('[useLivePreview] failed to load stream options: ', error);
        if (!cancelled) setStreamOptions(DEFAULT_LIVE_PREVIEW_OPTIONS);
      });
    return () => {
      cancelled = true;
    };
  }, [serial]);

  /// True while a `set_live_preview_options` invoke is in flight — the next
  /// requested options are stashed in `pendingOptionsRef` and applied once
  /// the current call resolves (latest wins). Coalescing matters because
  /// every apply restarts the scrcpy session (~1–2 s): without it, a burst
  /// of live-applied edits would queue one restart per change.
  const applyInFlightRef = useRef(false);
  const pendingOptionsRef = useRef<LivePreviewStreamOptions | null>(null);

  const applyStreamOptions = useCallback(
    (next: LivePreviewStreamOptions) => {
      if (!serial) return;
      if (applyInFlightRef.current) {
        pendingOptionsRef.current = next;
        return;
      }
      applyInFlightRef.current = true;
      setStreamOptionsApplying(true);
      debugLog(`[useLivePreview] applying stream options for ${serial}: `, next);
      const send = (options: LivePreviewStreamOptions): void => {
        void nativeClient
          .setLivePreviewOptions(serial, options)
          .then((applied) => setStreamOptions(applied))
          .catch((error: unknown) => {
            console.error('[useLivePreview] failed to apply stream options: ', error);
          })
          .finally(() => {
            const pending = pendingOptionsRef.current;
            pendingOptionsRef.current = null;
            if (pending) {
              send(pending);
            } else {
              applyInFlightRef.current = false;
              setStreamOptionsApplying(false);
            }
          });
      };
      send(next);
    },
    [serial],
  );

  const teardown = useCallback(() => {
    debugLog('[useLivePreview] teardown: stopping preview', { serial });
    // Invalidate any pending startLivePreview promise (see startGenerationRef)
    // and any frames still queued on the torn-down channel.
    startGenerationRef.current += 1;
    channelGenerationRef.current += 1;
    firstFrameSeenRef.current = false;
    if (startedRef.current) {
      startedRef.current = false;
      void nativeClient.stopLivePreview(serial).catch((error: unknown) => {
        console.error('[useLivePreview] failed to stop live preview: ', error);
      });
    }
    void writerRef.current?.close().catch(() => {});
    writerRef.current = null;
    decoderRef.current?.dispose();
    decoderRef.current = null;
    canvasElementRef.current = null;
    setVideoSize(null);
    // Only clear the imperative canvas mount — never touch React-managed nodes.
    if (canvasMountRef.current) canvasMountRef.current.innerHTML = '';
    touchDotRef.current = null;
    setHasCanvas(false);
    setConnectionState('idle');
    setControlInFlight(null);
  }, [serial]);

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
      // The canvas element hugs the decoded image exactly, so measuring it
      // directly maps the pointer onto the drawn frame regardless of how
      // the stage letterboxes it (rotation included). Falls back to the
      // mount rect only before the first canvas exists — touches are
      // dropped anyway until the session connects.
      const canvas = canvasElementRef.current;
      if (canvas) {
        const rect = canvas.getBoundingClientRect();
        if (rect.width > 0 && rect.height > 0) {
          const x = (event.clientX - rect.left) / rect.width;
          const y = (event.clientY - rect.top) / rect.height;
          return { x: Math.max(0, Math.min(1, x)), y: Math.max(0, Math.min(1, y)) };
        }
      }
      const rect = event.currentTarget.getBoundingClientRect();
      const x = (event.clientX - rect.left) / Math.max(1, rect.width);
      const y = (event.clientY - rect.top) / Math.max(1, rect.height);
      return { x: Math.max(0, Math.min(1, x)), y: Math.max(0, Math.min(1, y)) };
    },
    [],
  );

  const sendTouch = useCallback(
    (action: 'down' | 'move' | 'up' | 'cancel', x: number, y: number) => {
      // Drop touches while the session is still starting — the canvas mount
      // already shows the starting/boot overlay and pointer events would
      // otherwise queue a burst of "no active session" IPC errors (one per
      // pointermove) until the scrcpy control socket exists.
      if (!serial || connectionState !== 'connected') return;
      void nativeClient.injectTouch(serial, { action, x, y }).catch((error: unknown) => {
        console.error('[useLivePreview] failed to inject touch: ', error);
      });
    },
    [serial, connectionState],
  );

  /// Fire-and-forget a control command on the active serial. Logs errors but
  /// never throws — toolbar buttons are best-effort and must not crash the UI.
  /// `key` matches a HardwareControls button key so the strip can show the
  /// busy spinner on the right button while the command is in flight.
  const fireControl = useCallback(
    (key: string, fn: (serial: string) => Promise<void>): void => {
      if (!serial) return;
      debugLog(`[useLivePreview] toolbar: ${key} (serial=${serial})`);
      setControlInFlight(key);
      void fn(serial)
        .catch((error: unknown) => {
          console.error(`[useLivePreview] toolbar ${key} failed: `, error);
        })
        .finally(() => setControlInFlight(null));
    },
    [serial],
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

  /// Whether the touch-position indicator is drawn: on when the stream
  /// options request it and a session is live (touches aren't deliverable
  /// otherwise).
  const touchIndicators = streamOptions?.showTouches === true && connectionState === 'connected';

  const updateTouchDot = useCallback(
    (event: React.PointerEvent<HTMLElement>, phase: 'down' | 'move' | 'up') =>
      updateTouchDotElement(
        canvasMountRef.current,
        touchDotRef,
        event,
        phase,
        pointerInsideVideo(canvasElementRef.current, event.clientX, event.clientY),
      ),
    [],
  );

  const onPointerDown = useCallback(
    (event: React.PointerEvent<HTMLElement>) => {
      debugLog('[useLivePreview] pointer down event');
      event.currentTarget.setPointerCapture(event.pointerId);
      pointerActiveRef.current = true;
      if (touchIndicators) updateTouchDot(event, 'down');
      // Cancel any pending move — down takes priority.
      if (rafIdRef.current !== null) {
        cancelAnimationFrame(rafIdRef.current);
        rafIdRef.current = null;
        pendingMoveRef.current = null;
      }
      const { x, y } = normalizedPointer(event);
      sendTouch('down', x, y);
    },
    [normalizedPointer, sendTouch, touchIndicators, updateTouchDot],
  );

  const onPointerMove = useCallback(
    (event: React.PointerEvent<HTMLElement>) => {
      if (!pointerActiveRef.current) return;
      if (touchIndicators) updateTouchDot(event, 'move');
      const { x, y } = normalizedPointer(event);
      // Coalesce: store the latest position and schedule a single flush
      // at the next animation frame. This collapses bursts of pointermove
      // events (fired per pixel) into at most one `move` invoke per frame.
      pendingMoveRef.current = { x, y };
      if (rafIdRef.current === null) {
        rafIdRef.current = requestAnimationFrame(flushPendingMove);
      }
    },
    [normalizedPointer, flushPendingMove, touchIndicators, updateTouchDot],
  );

  const onPointerUp = useCallback(
    (event: React.PointerEvent<HTMLElement>) => {
      if (!pointerActiveRef.current) return;
      debugLog('[useLivePreview] pointer up event');
      pointerActiveRef.current = false;
      if (touchIndicators) updateTouchDot(event, 'up');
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
    [normalizedPointer, sendTouch, touchIndicators, updateTouchDot],
  );

  /// Mark the stream as ended — called when the backend pushes the
  /// end-of-stream marker (kind byte 2). Unlike `teardown` this does NOT
  /// invoke `stop_live_preview`: the session is already gone backend-side.
  const handleStreamEnd = useCallback(() => {
    debugLog('[useLivePreview] stream ended for: ', serial);
    startedRef.current = false;
    firstFrameSeenRef.current = false;
    void writerRef.current?.close().catch(() => {});
    writerRef.current = null;
    decoderRef.current?.dispose();
    decoderRef.current = null;
    canvasElementRef.current = null;
    setVideoSize(null);
    if (canvasMountRef.current) canvasMountRef.current.innerHTML = '';
    touchDotRef.current = null;
    setHasCanvas(false);
    setConnectionState('idle');
    setControlInFlight(null);
  }, [serial]);

  /// Handle a raw binary frame pushed over the native Tauri Channel.
  /// Payload layout: `[kind, keyframe, ...annexB]` (kind 0 = config,
  /// 1 = data, 2 = end-of-stream marker with no payload).
  const handleFrame = useCallback(
    (data: ArrayBuffer | Uint8Array | number[]) => {
      const buffer =
        data instanceof Uint8Array
          ? data
          : data instanceof ArrayBuffer
            ? new Uint8Array(data)
            : Uint8Array.from(data);
      if (buffer[0] === 2) {
        handleStreamEnd();
        return;
      }
      if (!firstFrameSeenRef.current) {
        firstFrameSeenRef.current = true;
        debugLog('[useLivePreview] frame: first frame received, marking connected');
        setConnectionState('connected');
      }
      // Track the intrinsic video size for letterbox-corrected touch
      // mapping. The decoder sets the canvas attributes once codec meta
      // arrives and again on any resolution change (e.g. rotation).
      const canvas = canvasElementRef.current;
      if (canvas && canvas.width > 0 && canvas.height > 0) {
        const { width, height } = canvas;
        setVideoSize((prev) =>
          prev && prev.width === width && prev.height === height ? prev : { width, height },
        );
      }
      const kind = buffer[0];
      const keyframe = buffer[1] === 1;
      const frameData = buffer.subarray(2);
      const writer = writerRef.current;
      if (!writer) return;
      // Hidden tab: drain the channel (keeps the session alive) but skip
      // decode — codec-config packets are tiny and still pass through so
      // the decoder stays primed. After re-showing, drop P/B-frames until
      // the next keyframe — they can't decode without a reference frame.
      if (kind === 1) {
        if (!activeRef.current) return;
        if (awaitingKeyframeRef.current) {
          if (!keyframe) return;
          awaitingKeyframeRef.current = false;
        }
      }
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
    [handleStreamEnd],
  );

  const startPreview = useCallback(() => {
    if (!serial || !canvasMountRef.current) return;
    debugLog('[useLivePreview] starting preview for serial: ', serial);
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
    canvasElementRef.current = element;
    setHasCanvas(true);

    const decoder = new WebCodecsVideoDecoder({ codec: ScrcpyVideoCodecId.H264, renderer });
    decoderRef.current = decoder;
    writerRef.current = decoder.writable.getWriter();

    startedRef.current = true;
    const generation = startGenerationRef.current;
    const channelGeneration = ++channelGenerationRef.current;
    void nativeClient
      .startLivePreview(serial, (frame) => {
        // Drop frames/markers pushed by an older, superseded channel —
        // they belong to a dead invoke and must not touch this decoder.
        if (channelGeneration !== channelGenerationRef.current) return;
        handleFrame(frame);
      })
      .then(() => {
        if (startGenerationRef.current !== generation) return; // superseded
        debugLog('[useLivePreview] start_live_preview invoked, connecting: ', serial);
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
  }, [serial, t, teardown, handleFrame]);

  const stopPreview = useCallback(() => {
    debugLog('[useLivePreview] action: stop preview');
    teardown();
  }, [teardown]);

  // Auto-start the stream once the panel mounts — a preview panel exists
  // because the user asked to stream this device. Guarded so it fires once
  // per mount (StrictMode remounts re-run it, which is desired: the first
  // mount's teardown already stopped the session).
  const autoStartedRef = useRef(false);
  useEffect(() => {
    if (autoStartedRef.current || !serial || !canvasMountRef.current) return;
    autoStartedRef.current = true;
    debugLog('[useLivePreview] auto-start on mount for: ', serial);
    startPreview();
  }, [serial, startPreview]);

  const actions: LivePreviewActions = {
    back: useCallback(() => fireControl('back', nativeClient.injectBack), [fireControl]),
    home: useCallback(() => fireControl('home', nativeClient.injectHome), [fireControl]),
    recent: useCallback(() => fireControl('recent', nativeClient.injectAppSwitch), [fireControl]),
    power: useCallback(() => fireControl('power', nativeClient.injectPower), [fireControl]),
    volumeUp: useCallback(() => fireControl('vol-up', nativeClient.injectVolumeUp), [fireControl]),
    volumeDown: useCallback(() => fireControl('vol-down', nativeClient.injectVolumeDown), [
      fireControl,
    ]),
    screenshot: useCallback(() => fireControl('screenshot', nativeClient.injectScreenshot), [
      fireControl,
    ]),
    rotate: useCallback(() => fireControl('rotate', nativeClient.rotateDevice), [fireControl]),
    screenOn: useCallback(() => fireControl('screen-on', nativeClient.screenOn), [fireControl]),
    screenOff: useCallback(() => fireControl('screen-off', nativeClient.screenOff), [fireControl]),
  };

  return {
    canvasMountRef,
    connectionState,
    errorMessage,
    hasCanvas,
    // Controls also lock while stream options are being applied — the
    // session is restarting then and input commands would be dropped.
    controlsDisabled: connectionState !== 'connected' || streamOptionsApplying,
    controlInFlight,
    streamOptions,
    streamOptionsApplying,
    applyStreamOptions,
    startPreview,
    stopPreview,
    actions,
    pointerHandlers: { onPointerDown, onPointerMove, onPointerUp },
    videoSize,
  };
}
