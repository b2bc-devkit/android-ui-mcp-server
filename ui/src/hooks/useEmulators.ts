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
    try {
      const data = await import('../nativeClient.js').then(({ nativeClient }) =>
        nativeClient.command<EmulatorsUpdatePayload>('emulators.list'),
      );
      if (data.success) {
        setAvds(data.avds || []);
        setError(null);
      } else {
        setAvds(data.avds || []);
        setError(data.error || null);
      }
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void fetchEmulators();
  }, [fetchEmulators]);

  // Subscribe to push updates from the backend (emulatorsUpdate events).
  // The backend broadcasts these whenever the emulator cache is refreshed
  // (e.g. after starting/stopping an AVD, or periodic snapshot refresh).
  useEffect(() => {
    const socket = socketRef.current;
    if (!socket) return;

    const onEmulatorsUpdate = (payload: EmulatorsUpdatePayload) => {
      if (payload.success) {
        setAvds(payload.avds || []);
        setError(null);
      } else {
        setAvds(payload.avds || []);
        setError(payload.error || null);
      }
      setLoading(false);
    };

    socket.on('emulators-update', onEmulatorsUpdate);
    return () => {
      socket.off('emulators-update', onEmulatorsUpdate);
    };
  }, [socketRef]);

  const refresh = useCallback(async () => {
    setLoading(true);
    try {
      const { nativeClient } = await import('../nativeClient.js');
      const data = await nativeClient.command<EmulatorsUpdatePayload>('emulators.refresh');
      if (data.success) {
        setAvds(data.avds || []);
        setError(null);
      } else {
        setError(data.error || null);
      }
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : String(cause));
    } finally {
      setLoading(false);
    }
  }, []);

  return { avds, error, loading, refresh };
}
