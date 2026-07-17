/**
 * @file Hook managing the emulator (AVD) list via Socket.IO pub/sub.
 *
 * Replaces the previous 30-second HTTP polling of `/emulators`. The server
 * pushes `emulators-update` events whenever the AVD list changes (background
 * refresh every 30s, after start/stop/rename/delete/create actions, and on
 * initial socket connect). A manual `refresh()` triggers `POST /emulators/refresh`
 * which forces an immediate refresh + broadcast.
 */

import { useCallback, useEffect, useState } from 'react';
import type { Socket } from 'socket.io-client';

/** A single Android Virtual Device, as reported by the server. */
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

/**
 * Subscribe to emulator list updates pushed by the server over Socket.IO.
 *
 * @param socketRef - Ref to the connected Socket.IO client.
 * @returns The current AVD list, error, loading flag, and a manual refresh fn.
 */
export function useEmulators(socketRef: React.RefObject<Socket | null>): {
  avds: EmulatorAvd[];
  error: string | null;
  loading: boolean;
  refresh: () => Promise<void>;
} {
  const [avds, setAvds] = useState<EmulatorAvd[]>([]);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);

  useEffect(() => {
    const socket = socketRef.current;
    if (!socket) return;

    const onUpdate = (payload: EmulatorsUpdatePayload) => {
      if (!payload) return;
      if (payload.success) {
        setAvds(payload.avds || []);
        setError(null);
      } else {
        setAvds(payload.avds || []);
        setError(payload.error || null);
      }
      setLoading(false);
    };

    socket.on('emulators-update', onUpdate);
    return () => {
      socket.off('emulators-update', onUpdate);
    };
  }, [socketRef]);

  const refresh = useCallback(async () => {
    setLoading(true);
    try {
      const res = await fetch('/emulators/refresh', { method: 'POST' });
      const data = (await res.json()) as EmulatorsUpdatePayload;
      if (data.success) {
        setAvds(data.avds || []);
        setError(null);
      } else {
        setError(data.error || null);
      }
    } catch {
      // The socket broadcast will still update the list; ignore fetch errors.
    } finally {
      setLoading(false);
    }
  }, []);

  return { avds, error, loading, refresh };
}
