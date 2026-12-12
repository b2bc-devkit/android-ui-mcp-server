/**
 * `useSnapshotFeed` — snapshot data sources: initial bootstrap, the
 * `getSnapshot` polling fallback (active while the push channel is not
 * connected), the QR-phase bootstrap re-fetch, and `adb-runtime-update`
 * event-bus subscription.
 */

import { useQuery } from '@tanstack/react-query';
import type React from 'react';
import { useEffect, useRef } from 'react';
import { nativeClient } from '../nativeClient.js';
import type { AdbRuntime, BootstrapPayload, Snapshot } from '../types.js';
import { EMPTY_SNAPSHOT } from '../types.js';
import { debugLog } from '../utils/debugLog.js';
import { normalizeSnapshot } from '../utils/sessionHelpers.js';
import { freshestWizardProgress } from '../utils/wizardProgress.js';
import { useBootstrap } from './useBootstrap.js';
import type { UiEventBus } from './useUiEvents.js';

/**
 * Props for the {@link useSnapshotFeed} hook.
 */
export interface UseSnapshotFeedArgs {
  /** Translation function for the active locale. */
  t: (key: string) => string;
  /** Snapshot state setter. */
  setSnapshot: React.Dispatch<React.SetStateAction<Snapshot>>;
  /** Replace the Diagnostics log with a fresh server log array (merged with frontend lines). */
  replaceServerLogs: (serverLogs: string[]) => void;
  /** Setters for bootstrap-provided values. */
  setQrImage: (value: string) => void;
  setServiceName: (value: string) => void;
  setAdbRuntime: (value: AdbRuntime | null) => void;
  /** Current UI event channel state (drives the polling fallback). */
  channelState: string;
  /** UI event bus ref for `adb-runtime-update` events. */
  eventBusRef: React.RefObject<UiEventBus | null>;
  /** Current snapshot phase + pairing method (drives QR re-fetch). */
  phase: string;
  pairingMethod: string | null | undefined;
  /** Error toast callback. */
  showError: (
    title: string,
    details?: string | Error | unknown,
    options?: { t?: (key: string) => string },
  ) => void;
}

/**
 * Return value of {@link useSnapshotFeed}.
 */
export interface SnapshotFeed {
  /** The last successful bootstrap payload (QR image, service name, ADB info, app version). */
  bootstrapData: BootstrapPayload | undefined;
}

/**
 * Hook wiring all snapshot data sources.
 *
 * @param args - The {@link UseSnapshotFeedArgs} for the hook.
 * @returns The {@link SnapshotFeed} bundle.
 */
export function useSnapshotFeed({
  t,
  setSnapshot,
  replaceServerLogs,
  setQrImage,
  setServiceName,
  setAdbRuntime,
  channelState,
  eventBusRef,
  phase,
  pairingMethod,
  showError,
}: UseSnapshotFeedArgs): SnapshotFeed {
  // ── Bootstrap ──────────────────────────────────────────────────────────
  const { data: bootstrapData, error: bootstrapError } = useBootstrap();

  useEffect(() => {
    if (!bootstrapData) return;
    debugLog('[useSnapshotFeed] bootstrap received, applying to state');
    setQrImage(bootstrapData.qrImageDataUrl);
    setServiceName(bootstrapData.serviceName);
    setAdbRuntime(bootstrapData.adb || null);
    const bootSnap = normalizeSnapshot(bootstrapData.diagnostics);
    replaceServerLogs(bootSnap.logs);
    setSnapshot((previous) => ({
      ...bootSnap,
      wizardProgress: freshestWizardProgress(previous.wizardProgress, bootSnap.wizardProgress),
      logs: EMPTY_SNAPSHOT.logs,
    }));
  }, [bootstrapData, setSnapshot, setQrImage, setServiceName, setAdbRuntime, replaceServerLogs]);

  // Re-fetch bootstrap when entering QR discovery phase (new QR code)
  const prevQrPhaseRef = useRef(false);
  useEffect(() => {
    const inQrPhase = phase === 'discovering-pairing-endpoint' && pairingMethod === 'qr';
    if (!inQrPhase) {
      prevQrPhaseRef.current = false;
      return;
    }
    if (prevQrPhaseRef.current) return;
    prevQrPhaseRef.current = true;
    debugLog('[useSnapshotFeed] entering QR phase, re-fetching bootstrap for fresh QR code');

    let active = true;
    void nativeClient
      .getBootstrap()
      .then((data) => {
        if (!active) return;
        if (data.qrImageDataUrl) setQrImage(data.qrImageDataUrl);
        if (data.serviceName) setServiceName(data.serviceName);
      })
      .catch((error) => {
        console.error('[useSnapshotFeed] QR phase bootstrap re-fetch failed:', error);
        // Best-effort refresh; the next native event will update the snapshot.
      });
    return () => {
      active = false;
    };
    // oxlint-disable-next-line react-hooks/exhaustive-deps
  }, [phase, pairingMethod]);

  useEffect(() => {
    if (!bootstrapError) return;
    const message =
      bootstrapError instanceof Error ? bootstrapError.message : String(bootstrapError);
    console.error('[useSnapshotFeed] bootstrap error:', message, bootstrapError);
    showError(`${t('bootstrapError')}: ${message}`, bootstrapError, { t });
  }, [bootstrapError, showError, t]);

  // ── Polling (fallback for snapshot pushes) ─────────────────────────────
  // The backend pushes `diagnostic-snapshot` events over the Tauri Channel
  // (snapshot_broadcaster in diagnostics.rs). When the channel is connected,
  // polling is redundant — both hit build_snapshot() at the same cadence.
  // Polling is only enabled as a fallback while the channel is not connected
  // (connecting / error / inactive), so the UI still updates during reconnects.
  const { data: pingSnapshot } = useQuery({
    queryKey: ['startup-status-ping'],
    queryFn: () => nativeClient.getSnapshot(),
    refetchInterval: channelState === 'connected' ? false : 2000,
    refetchIntervalInBackground: true,
    retry: 1,
  });

  useEffect(() => {
    if (!pingSnapshot) return;
    // Logs live outside the snapshot (useLogBuffer); frontend-only lines are
    // re-merged so console captures survive snapshot replacements.
    if (Array.isArray(pingSnapshot.logs)) replaceServerLogs(pingSnapshot.logs);
    setSnapshot((prev) => {
      // When the channel is connected, trust pushed events for live tool activity state.
      const preserveRealtimeState = channelState === 'connected';
      const normalized = normalizeSnapshot({
        ...prev,
        ...pingSnapshot,
        ...(preserveRealtimeState
          ? {
              activeTools: prev.activeTools,
              aiAgents: prev.aiAgents,
              toolProgress: prev.toolProgress,
            }
          : {}),
        logs: EMPTY_SNAPSHOT.logs,
      });
      return {
        ...normalized,
        wizardProgress: freshestWizardProgress(prev.wizardProgress, normalized.wizardProgress),
      };
    });
  }, [pingSnapshot, channelState, setSnapshot, replaceServerLogs]);

  // ── ADB runtime updates via UI event channel ─────────────────────────
  useEffect(() => {
    const eventBus = eventBusRef.current;
    if (!eventBus) return;

    const onAdbRuntimeUpdate = (info: AdbRuntime) => {
      setAdbRuntime(info);
    };

    eventBus.on('adb-runtime-update', onAdbRuntimeUpdate);

    return () => {
      eventBus.off('adb-runtime-update', onAdbRuntimeUpdate);
    };
  }, [eventBusRef, setAdbRuntime]);

  return { bootstrapData };
}
