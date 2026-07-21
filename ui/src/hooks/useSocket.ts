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

  useEffect(() => {
    const socket = new NativeSocket();
    socketRef.current = socket;
    let active = true;

    const handleEvent = (event: UiEvent) => {
      if (!active) return;
      switch (event.type) {
        case 'snapshot': {
          const snapshot = normalizeSnapshot(event.data.snapshot);
          socket.dispatch('diagnostic-snapshot', snapshot);
          onSnapshot(snapshot);
          break;
        }
        case 'adbRuntime':
          socket.dispatch('adb-runtime-update', event.data.runtime);
          break;
        case 'log':
          socket.dispatch('diagnostic-log', { line: event.data.line });
          onLogLine(event.data.line);
          break;
        case 'adbDownloadProgress':
          socket.dispatch('adb-download-progress', event.data);
          break;
        case 'emulatorsUpdate':
          socket.dispatch('emulators-update', event.data);
          break;
        case 'imageInstallProgress':
          socket.dispatch('image-install-progress', event.data);
          break;
        case 'serverState':
          if (event.data.state === 'stopping') {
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
        socket.setConnected(true);
        setSocketState('connected');
      })
      .catch((error: unknown) => {
        if (!active) return;
        setSocketState('error');
        _onError(error instanceof Error ? error.message : String(error));
      });

    return () => {
      active = false;
      socket.disconnect();
      socketRef.current = null;
    };
  }, [onSnapshot, onLogLine, _onError]);

  return { socketState, setSocketState, socketRef, transportRef };
}
