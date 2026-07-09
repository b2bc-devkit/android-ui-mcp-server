/**
 * React hook that manages the Socket.io connection for the admin UI.
 *
 * On mount it opens a websocket connection to the server and keeps a
 * {@link SocketState} value in sync with the connection lifecycle.
 * Two server-pushed events are handled:
 *
 * - `'diagnostic-snapshot'` — a full snapshot; normalized and forwarded
 *   to the `onSnapshot` callback.
 * - `'diagnostic-log'` — a single log line; forwarded to `onLogLine`.
 *
 * The current transport choice (`'usb' | 'wifi' | null`) is tracked in a ref
 * so the `connect_error` / `disconnect` handlers can decide whether a dropped
 * connection should transition to `'inactive'` (USB — expected) or
 * `'error'` / `'connecting'` (WiFi — keep retrying).
 *
 * @param onSnapshot - Called with a normalized {@link Snapshot} on every
 *   `'diagnostic-snapshot'` event.
 * @param onLogLine - Called with a log string on every `'diagnostic-log'` event.
 * @param onError - Called with an error message string on `connect_error`
 *   (only when transport is not USB).
 * @returns An object containing the reactive `socketState`, its setter, a ref
 *   to the underlying `Socket`, and a ref to the current transport choice.
 */

import { useEffect, useRef, useState } from 'react';
import { io, type Socket } from 'socket.io-client';
import type { Snapshot, SocketState, TransportChoice } from '../types.js';
import { normalizeSnapshot } from '../utils/sessionHelpers.js';

export function useSocket(
  onSnapshot: (snapshot: Snapshot) => void,
  onLogLine: (line: string) => void,
  onError: (message: string) => void,
): {
  socketState: SocketState;
  setSocketState: (state: SocketState) => void;
  socketRef: React.RefObject<Socket | null>;
  transportRef: React.RefObject<TransportChoice>;
} {
  const [socketState, setSocketState] = useState<SocketState>('connecting');
  const socketRef = useRef<Socket | null>(null);
  const transportRef = useRef<TransportChoice>(null);

  // biome-ignore lint/correctness/useExhaustiveDependencies: socket is created once on mount; callbacks are captured intentionally
  useEffect(() => {
    const socket: Socket = io({
      path: '/socket.io',
      transports: ['websocket'],
      reconnection: false,
    });
    socketRef.current = socket;

    socket.on('connect', () => {
      setSocketState('connected');
    });

    socket.on('connect_error', (error: Error) => {
      if (transportRef.current === 'usb') {
        setSocketState('inactive');
        return;
      }
      setSocketState('error');
      onError(error.message);
    });

    socket.on('disconnect', () => {
      if (transportRef.current === 'usb') {
        setSocketState('inactive');
      }
    });

    socket.on('diagnostic-snapshot', (next: Snapshot) => {
      onSnapshot(normalizeSnapshot(next));
    });

    socket.on('diagnostic-log', (payload: { line?: string }) => {
      if (payload?.line) {
        onLogLine(payload.line);
      }
    });

    return () => {
      socket.disconnect();
    };
  }, []);

  return { socketState, setSocketState, socketRef, transportRef };
}
