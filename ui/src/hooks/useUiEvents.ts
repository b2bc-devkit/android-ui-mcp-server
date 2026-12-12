import { useEffect, useRef, useState } from 'react';
import { nativeClient, type UiEvent } from '../nativeClient.js';
import type { Snapshot, ChannelState, TransportChoice, WizardProgress } from '../types.js';
import { debugLog } from '../utils/debugLog.js';
import { normalizeSnapshot } from '../utils/sessionHelpers.js';

type Listener = (...args: any[]) => void;

/** Small compatibility event facade backed by one native Tauri Channel. */
export class UiEventBus {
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
 * Pure revision-gap detector — extracted from `useUiEvents` so it can be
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
): { gap: boolean; nextRevision: number; revision?: number } {
  if (!('revision' in event.data)) {
    return { gap: false, nextRevision: lastRevision };
  }
  const revision = event.data.revision;
  const gap = lastRevision >= 0 && revision > lastRevision + 1;
  const nextRevision = Math.max(revision, lastRevision);
  return { gap, nextRevision, revision };
}

export function useUiEvents(
  onSnapshot: (snapshot: Snapshot, hasLogs: boolean) => void,
  onLogLine: (line: string) => void,
  _onError: (message: string) => void,
  onWizardProgress?: (progress: WizardProgress) => void,
): {
  channelState: ChannelState;
  setChannelState: (state: ChannelState) => void;
  eventBusRef: React.RefObject<UiEventBus | null>;
  transportRef: React.RefObject<TransportChoice>;
} {
  const [channelState, setChannelState] = useState<ChannelState>('connecting');
  const eventBusRef = useRef<UiEventBus | null>(null);
  const transportRef = useRef<TransportChoice>(null);

  // Store the latest callbacks in refs so the subscription effect can run
  // once (on mount) without re-subscribing when callback identities change.
  // Re-subscribing on every render creates a new UiEventBus, but the
  // adb-runtime-update listener (registered in a separate effect in App.tsx)
  // is only registered once on the initial UiEventBus — so subsequent
  // UiEventBuss have no listeners and events are silently lost.
  const onSnapshotRef = useRef(onSnapshot);
  const onLogLineRef = useRef(onLogLine);
  const onErrorRef = useRef(_onError);
  const onWizardProgressRef = useRef(onWizardProgress);
  onSnapshotRef.current = onSnapshot;
  onLogLineRef.current = onLogLine;
  onErrorRef.current = _onError;
  onWizardProgressRef.current = onWizardProgress;

  useEffect(() => {
    debugLog('[useUiEvents] effect: subscribing to UI events');
    const eventBus = new UiEventBus();
    eventBusRef.current = eventBus;
    let active = true;
    // Last revision seen on the bus — used to detect gaps (missed events).
    // On a gap, we re-fetch the full bootstrap to resync. Initialized to -1
    // so the first event is never treated as a gap: the backend stamps the
    // initial snapshot/adbRuntime with the bus's current revision, which
    // becomes the baseline for subsequent broadcasts.
    let lastRevision = -1;
    let resyncing = false;

    const triggerResync = (reason: string) => {
      if (resyncing || !active) return;
      resyncing = true;
      console.warn(`[useUiEvents] event gap detected (${reason}); re-fetching bootstrap`);
      void nativeClient
        .getBootstrap()
        .then((payload) => {
          if (!active) return;
          debugLog('[useUiEvents] bootstrap resync received');
          onSnapshotRef.current(
            normalizeSnapshot(payload.diagnostics),
            Array.isArray(payload.diagnostics?.logs),
          );
        })
        .catch((error: unknown) => {
          console.error(`[useUiEvents] bootstrap resync failed:`, error);
        })
        .finally(() => {
          resyncing = false;
        });
    };

    const handleEvent = (event: UiEvent) => {
      if (!active) return;
      // Gap detection: events with a `revision` field must be monotonic.
      // A gap means we missed one or more broadcasts (e.g. the channel's
      // bounded queue dropped a packet) → re-fetch the full bootstrap.
      const { gap, nextRevision, revision } = detectRevisionGap(event, lastRevision);
      if (gap) {
        triggerResync(`expected ${lastRevision + 1}, got ${revision}`);
        // Continue processing this event — the resync will overwrite
        // any inconsistent state once it arrives.
      }
      lastRevision = nextRevision;
      switch (event.type) {
        case 'snapshot': {
          // Pushed snapshots omit `logs` (lines stream via `log` events).
          const raw = event.data.snapshot;
          onSnapshotRef.current(normalizeSnapshot(raw), Array.isArray(raw?.logs));
          break;
        }
        case 'adbRuntime':
          eventBus.dispatch('adb-runtime-update', event.data.runtime);
          break;
        case 'log':
          onLogLineRef.current(event.data.line);
          break;
        case 'emulatorsUpdate':
          eventBus.dispatch('emulators-update', event.data);
          break;
        case 'imageInstallProgress':
          eventBus.dispatch('image-install-progress', event.data);
          break;
        case 'serverState':
          if (event.data.state === 'stopping') {
            debugLog('[useUiEvents] server stopping → disconnect');
            eventBus.dispatch('disconnect', 'server-stopping');
            setChannelState('inactive');
          }
          break;
        case 'wizardProgress':
          onWizardProgressRef.current?.(event.data.progress);
          break;
      }
    };

    void nativeClient
      .subscribeUiEvents(handleEvent)
      .then(() => {
        if (!active) return;
        debugLog('[useUiEvents] subscribed successfully, connected');
        eventBus.setConnected(true);
        setChannelState('connected');
      })
      .catch((error: unknown) => {
        if (!active) return;
        console.error('[useUiEvents] subscribe failed:', error);
        setChannelState('error');
        onErrorRef.current(error instanceof Error ? error.message : String(error));
      });

    return () => {
      debugLog('[useUiEvents] cleanup: disconnecting');
      active = false;
      eventBus.disconnect();
      eventBusRef.current = null;
    };
    // Empty dependency array — subscribe once on mount, never re-subscribe.
    // Callbacks are accessed via refs so they're always up-to-date.
  }, []);

  return { channelState, setChannelState, eventBusRef, transportRef };
}
