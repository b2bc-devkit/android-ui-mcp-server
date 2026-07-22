import { useEffect, useRef, useState } from 'react';
import { nativeClient, type UiEvent } from '../nativeClient.js';
import type { Snapshot, SocketState, TransportChoice } from '../types.js';
import { normalizeSnapshot } from '../utils/sessionHelpers.js';

type Listener = (...args: any[]) => void;

/** Small compatibility event facade backed by one native Tauri Channel. */
export class NativeSocket {
  connected = false;
  private readonly listeners = new Map<string, Set<Listener>>();

  on(event: string, listener: Listener): this {
    const listeners = this.listeners.get(event) ?? new Set<Listener>();
    listeners.add(listener);
    this.listeners.set(event, listeners);
    return this;
  }

  off(event: string, listener: Listener): this {
    this.listeners.get(event)?.delete(listener);
    return this;
  }

  disconnect(): void {
    this.connected = false;
    this.dispatch('disconnect', 'native-channel-closed');
  }

  setConnected(connected: boolean): void {
    this.connected = connected;
    this.dispatch(
      connected ? 'connect' : 'disconnect',
      connected ? undefined : 'native-channel-closed',
    );
  }

  dispatch(event: string, ...args: unknown[]): void {
    for (const listener of this.listeners.get(event) ?? []) listener(...args);
  }
}

/**
 * Pure revision-gap detector — extracted from `useSocket` so it can be
 * unit-tested without React. Returns `true` when a gap is detected (the
 * caller should re-fetch the bootstrap) and updates the tracked revision.
 *
 * Rules:
 * - `lastRevision = -1` (initial) → first event is never a gap.
 * - `revision > lastRevision + 1` → gap (missed one or more events).
 * - `revision <= lastRevision` → duplicate/out-of-order, no gap.
 * - Events without a `revision` field are ignored (return `false`).
 */
export function detectRevisionGap(
  event: UiEvent,
  lastRevision: number,
): { gap: boolean; nextRevision: number } {
  if (!('revision' in event.data)) {
    return { gap: false, nextRevision: lastRevision };
  }
  const revision = event.data.revision;
  const gap = lastRevision >= 0 && revision > lastRevision + 1;
  const nextRevision = Math.max(revision, lastRevision);
  return { gap, nextRevision };
}

export function useSocket(
  onSnapshot: (snapshot: Snapshot) => void,
  onLogLine: (line: string) => void,
  _onError: (message: string) => void,
): {
  socketState: SocketState;
  setSocketState: (state: SocketState) => void;
  socketRef: React.RefObject<NativeSocket | null>;
  transportRef: React.RefObject<TransportChoice>;
} {
  const [socketState, setSocketState] = useState<SocketState>('connecting');
  const socketRef = useRef<NativeSocket | null>(null);
  const transportRef = useRef<TransportChoice>(null);

  // Store the latest callbacks in refs so the subscription effect can run
  // once (on mount) without re-subscribing when callback identities change.
  // Re-subscribing on every render creates a new NativeSocket, but the
  // adb-runtime-update listener (registered in a separate effect in App.tsx)
  // is only registered once on the initial NativeSocket — so subsequent
  // NativeSockets have no listeners and events are silently lost.
  const onSnapshotRef = useRef(onSnapshot);
  const onLogLineRef = useRef(onLogLine);
  const onErrorRef = useRef(_onError);
  onSnapshotRef.current = onSnapshot;
  onLogLineRef.current = onLogLine;
  onErrorRef.current = _onError;

  useEffect(() => {
    console.debug('[useSocket] effect: subscribing to UI events');
    const socket = new NativeSocket();
    socketRef.current = socket;
    let active = true;
    // Last revision seen on the bus — used to detect gaps (missed events).
    // On a gap, we re-fetch the full bootstrap to resync. Initialized to -1
    // so the first event (revision 0) is not treated as a gap.
    let lastRevision = -1;
    let resyncing = false;

    const triggerResync = (reason: string) => {
      if (resyncing || !active) return;
      resyncing = true;
      console.warn(`[useSocket] event gap detected (${reason}); re-fetching bootstrap`);
      void nativeClient
        .getBootstrap()
        .then((payload) => {
          if (!active) return;
          console.debug('[useSocket] bootstrap resync received');
          const snapshot = normalizeSnapshot(payload.diagnostics);
          socket.dispatch('diagnostic-snapshot', snapshot);
          onSnapshotRef.current(snapshot);
        })
        .catch((error: unknown) => {
          console.error(`[useSocket] bootstrap resync failed:`, error);
        })
        .finally(() => {
          resyncing = false;
        });
    };

    const handleEvent = (event: UiEvent) => {
      if (!active) return;
      console.debug('[useSocket] event received:', event.type);
      // Gap detection: events with a `revision` field must be monotonic.
      // A gap means we missed one or more broadcasts (e.g. the channel's
      // bounded queue dropped a packet) → re-fetch the full bootstrap.
      const { gap, nextRevision } = detectRevisionGap(event, lastRevision);
      if (gap) {
        triggerResync(`expected ${lastRevision + 1}, got ${event.data.revision}`);
        // Continue processing this event — the resync will overwrite
        // any inconsistent state once it arrives.
      }
      lastRevision = nextRevision;
      switch (event.type) {
        case 'snapshot': {
          console.debug('[useSocket] dispatching snapshot');
          const snapshot = normalizeSnapshot(event.data.snapshot);
          socket.dispatch('diagnostic-snapshot', snapshot);
          onSnapshotRef.current(snapshot);
          break;
        }
        case 'adbRuntime':
          console.debug('[useSocket] dispatching adb-runtime-update');
          socket.dispatch('adb-runtime-update', event.data.runtime);
          break;
        case 'log':
          socket.dispatch('diagnostic-log', { line: event.data.line });
          onLogLineRef.current(event.data.line);
          break;
        case 'emulatorsUpdate':
          console.debug('[useSocket] dispatching emulators-update');
          socket.dispatch('emulators-update', event.data);
          break;
        case 'imageInstallProgress':
          socket.dispatch('image-install-progress', event.data);
          break;
        case 'serverState':
          if (event.data.state === 'stopping') {
            console.debug('[useSocket] server stopping → disconnect');
            socket.dispatch('disconnect', 'server-stopping');
            setSocketState('inactive');
          }
          break;
      }
    };

    void nativeClient
      .subscribeUiEvents(handleEvent)
      .then(() => {
        if (!active) return;
        console.debug('[useSocket] subscribed successfully, connected');
        socket.setConnected(true);
        setSocketState('connected');
      })
      .catch((error: unknown) => {
        if (!active) return;
        console.error('[useSocket] subscribe failed:', error);
        setSocketState('error');
        onErrorRef.current(error instanceof Error ? error.message : String(error));
      });

    return () => {
      console.debug('[useSocket] cleanup: disconnecting');
      active = false;
      socket.disconnect();
      socketRef.current = null;
    };
    // Empty dependency array — subscribe once on mount, never re-subscribe.
    // Callbacks are accessed via refs so they're always up-to-date.
  }, []);

  return { socketState, setSocketState, socketRef, transportRef };
}
