/**
 * @file Hook managing the emulator (AVD) list via Socket.IO pub/sub.
 *
 * The server pushes `emulators-update` events whenever the AVD list changes
 * (background refresh every 30s, after start/stop/rename/delete/create actions,
 * and on initial socket connect). A manual `refresh()` triggers
 * `POST /emulators/refresh` which forces an immediate refresh + broadcast.
 *
 * As a fallback (in case the Socket.IO event is missed due to a race condition
 * or connection issue), the hook also fetches `/emulators` via HTTP on mount
 * and when the socket connects.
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

  // HTTP fallback: fetch /emulators directly. Used on mount and when the
  // socket connects, in case the emulators-update event is missed.
  const fetchEmulators = useCallback(async () => {
    try {
      const res = await fetch('/emulators', { cache: 'no-store' });
      const data = (await res.json()) as EmulatorsUpdatePayload;
      if (data.success) {
        setAvds(data.avds || []);
        setError(null);
      } else {
        setAvds(data.avds || []);
        setError(data.error || null);
      }
    } catch {
      // Ignore — the socket broadcast will still update the list.
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    // Always fetch on mount via HTTP — don't wait for the socket to connect.
    // The socket may be in "connecting" state (or may never connect if the
    // Socket.IO layer is misconfigured), and without this unconditional fetch
    // the loading spinner would spin forever.
    void fetchEmulators();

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

    // When the socket connects, fetch the current list as a fallback.
    // The backend's on-connect handler emits emulators-update, but if the
    // listener wasn't registered yet (race condition), the event is lost.
    // This fetch ensures we always have data after a connection.
    const onConnect = () => {
      void fetchEmulators();
    };

    socket.on('emulators-update', onUpdate);
    socket.on('connect', onConnect);

    // If the socket is already connected, fetch immediately.
    if (socket.connected) {
      void fetchEmulators();
    }

    return () => {
      socket.off('emulators-update', onUpdate);
      socket.off('connect', onConnect);
    };
  }, [socketRef, fetchEmulators]);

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
