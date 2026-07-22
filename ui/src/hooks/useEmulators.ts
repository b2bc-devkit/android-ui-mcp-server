import { useCallback, useEffect, useState } from 'react';
import type { NativeSocket } from './useSocket.js';

export interface EmulatorAvd {
  name: string;
  path: string | null;
  target: string | null;
  based: string | null;
  tagAbi: string | null;
  running: boolean;
  serial: string | null;
}

interface EmulatorsUpdatePayload {
  success: boolean;
  avds?: EmulatorAvd[];
  error?: string;
}

export function useEmulators(socketRef: React.RefObject<NativeSocket | null>): {
  avds: EmulatorAvd[];
  error: string | null;
  loading: boolean;
  refresh: () => Promise<void>;
} {
  const [avds, setAvds] = useState<EmulatorAvd[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);

  const fetchEmulators = useCallback(async () => {
    console.debug('[useEmulators] fetchEmulators called');
    try {
      const data = await import('../nativeClient.js').then(({ nativeClient }) =>
        nativeClient.command<EmulatorsUpdatePayload>('emulators.list'),
      );
      console.debug('[useEmulators] list result:', data.success, 'avds:', data.avds?.length ?? 0);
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
    console.debug('[useEmulators] effect: initial fetch');
    void fetchEmulators();
  }, [fetchEmulators]);

  // Subscribe to push updates from the backend (emulatorsUpdate events).
  // The backend broadcasts these whenever the emulator cache is refreshed
  // (e.g. after starting/stopping an AVD, or periodic snapshot refresh).
  useEffect(() => {
    const socket = socketRef.current;
    if (!socket) {
      console.warn('[useEmulators] socket not available for subscription');
      return;
    }

    const onEmulatorsUpdate = (payload: EmulatorsUpdatePayload) => {
      console.debug('[useEmulators] emulators-update event:', payload.success, 'avds:', payload.avds?.length ?? 0);
      if (payload.success) {
        setAvds(payload.avds || []);
        setError(null);
      } else {
        setAvds(payload.avds || []);
        setError(payload.error || null);
      }
      setLoading(false);
    };

    console.debug('[useEmulators] subscribing to emulators-update events');
    socket.on('emulators-update', onEmulatorsUpdate);
    return () => {
      console.debug('[useEmulators] unsubscribing from emulators-update events');
      socket.off('emulators-update', onEmulatorsUpdate);
    };
  }, [socketRef]);

  const refresh = useCallback(async () => {
    console.debug('[useEmulators] refresh called');
    setLoading(true);
    try {
      const { nativeClient } = await import('../nativeClient.js');
      const data = await nativeClient.command<EmulatorsUpdatePayload>('emulators.refresh');
      console.debug('[useEmulators] refresh result:', data.success);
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
