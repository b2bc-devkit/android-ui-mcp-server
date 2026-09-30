import { useCallback, useEffect, useState } from 'react';
import { nativeClient } from '../nativeClient.js';
import type { EmulatorAvd } from '../types.js';
import { debugLog } from '../utils/debugLog.js';
import type { UiEventBus } from './useUiEvents.js';

export type { EmulatorAvd };

interface EmulatorsUpdatePayload {
  success: boolean;
  avds?: EmulatorAvd[];
  error?: string;
}

export function useEmulators(eventBusRef: React.RefObject<UiEventBus | null>): {
  avds: EmulatorAvd[];
  error: string | null;
  loading: boolean;
  refresh: () => Promise<void>;
} {
  const [avds, setAvds] = useState<EmulatorAvd[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);

  const fetchEmulators = useCallback(async () => {
    debugLog('[useEmulators] fetchEmulators called');
    try {
      const data = await nativeClient.command<EmulatorsUpdatePayload>('emulators.list');
      debugLog('[useEmulators] list result:', data.success, 'avds:', data.avds?.length ?? 0);
      if (data.success) {
        setAvds(data.avds || []);
        setError(null);
      } else {
        setAvds(data.avds || []);
        setError(data.error || null);
      }
    } catch (cause) {
      console.error('[useEmulators] fetchEmulators failed:', cause);
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    debugLog('[useEmulators] effect: initial fetch');
    void fetchEmulators();
  }, [fetchEmulators]);

  // Subscribe to push updates from the backend (emulatorsUpdate events).
  // The backend broadcasts these whenever the emulator cache is refreshed
  // (e.g. after starting/stopping an AVD, or periodic snapshot refresh).
  useEffect(() => {
    const eventBus = eventBusRef.current;
    if (!eventBus) {
      console.warn('[useEmulators] event bus not available for subscription');
      return;
    }

    const onEmulatorsUpdate = (payload: EmulatorsUpdatePayload) => {
      debugLog('[useEmulators] emulators-update event:', payload.success, 'avds:', payload.avds?.length ?? 0);
      if (payload.success) {
        setAvds(payload.avds || []);
        setError(null);
      } else {
        setAvds(payload.avds || []);
        setError(payload.error || null);
      }
      setLoading(false);
    };

    debugLog('[useEmulators] subscribing to emulators-update events');
    eventBus.on('emulators-update', onEmulatorsUpdate);
    return () => {
      debugLog('[useEmulators] unsubscribing from emulators-update events');
      eventBus.off('emulators-update', onEmulatorsUpdate);
    };
  }, [eventBusRef]);

  const refresh = useCallback(async () => {
    debugLog('[useEmulators] refresh called');
    setLoading(true);
    try {
      const data = await nativeClient.command<EmulatorsUpdatePayload>('emulators.refresh');
      debugLog('[useEmulators] refresh result:', data.success);
      if (data.success) {
        setAvds(data.avds || []);
        setError(null);
      } else {
        setError(data.error || null);
      }
    } catch (cause) {
      console.error('[useEmulators] refresh failed:', cause);
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setLoading(false);
    }
  }, []);

  return { avds, error, loading, refresh };
}
