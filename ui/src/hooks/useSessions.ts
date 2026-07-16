/**
 * `useSessions` — manages session-related state and control handlers.
 *
 * Owns the quick-reconnect IP/port inputs, the in-flight session action
 * tracker, and the async handlers for stopping/restarting the ADB server,
 * disconnecting/reconnecting individual sessions, and triggering a quick
 * reconnect to a saved endpoint. Also auto-fills the quick-reconnect fields
 * from the first WiFi session's endpoint when they are empty.
 */

import { useEffect, useRef, useState } from 'react';
import type { Snapshot } from '../types.js';
import { getSessionDedupKey } from '../utils/sessionHelpers.js';

/**
 * @param snapshot - The current diagnostic snapshot from the server.
 * @param t - Translation function used for status messages.
 * @param setSnapshot - State setter for the snapshot.
 * @param showSuccess - Displays a success toast.
 * @param showInfo - Displays an info toast.
 * @param showError - Displays an error toast with a Details button.
 * @returns An object with quick-reconnect state, the in-flight action key,
 *   and the five session/server control handlers.
 */
export function useSessions(
  snapshot: Snapshot,
  t: (key: string) => string,
  setSnapshot: React.Dispatch<React.SetStateAction<Snapshot>>,
  showSuccess: (title: string) => void,
  showInfo: (title: string) => void,
  showError: (
    title: string,
    details?: string | Error | unknown,
    options?: { t?: (key: string) => string },
  ) => void,
): {
  quickConnectIp: string;
  setQuickConnectIp: React.Dispatch<React.SetStateAction<string>>;
  quickConnectPort: string;
  setQuickConnectPort: React.Dispatch<React.SetStateAction<string>>;
  sessionActionInFlight: string | null;
  onStopServer: () => Promise<void>;
  onRestartServer: () => Promise<void>;
  onDownloadAdb: () => Promise<void>;
  onShutdownServer: () => Promise<void>;
  onDisconnectSession: (sessionId: string) => Promise<void>;
  onDisconnectAgent: (agentId: string) => Promise<void>;
  onReconnectSession: (sessionId: string) => Promise<void>;
  onKillSession: (sessionId: string) => Promise<void>;
  onKillAndNoReconnectSession: (sessionId: string) => Promise<void>;
  onQuickReconnectEndpoint: () => Promise<void>;
} {
  const [quickConnectIp, setQuickConnectIp] = useState('');
  const [quickConnectPort, setQuickConnectPort] = useState('');
  const [sessionActionInFlight, setSessionActionInFlight] = useState<string | null>(null);
  const mountedRef = useRef(true);
  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
    };
  }, []);

  /**
   * POST a JSON payload to the given URL and throw on non-OK or
   * `success: false` responses.
   *
   * @param url - The control endpoint path.
   * @param payload - The JSON-serializable request body.
   * @returns The parsed JSON response.
   */
  const postJson = async <T = { success?: boolean; error?: string }>(
    url: string,
    payload: unknown,
  ): Promise<T> => {
    const response = await fetch(url, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(payload),
    });
    const data = (await response.json()) as { success?: boolean; error?: string };
    if (!response.ok || !data.success) {
      throw new Error(data.error || `Request failed: ${response.status}`);
    }
    return data as T;
  };

  // Auto-fill quick reconnect fields from the first WiFi session endpoint.
  useEffect(() => {
    const firstWifiSession = snapshot.activeSessions.find(
      (session) => session.transport === 'wifi',
    );
    const endpoint = firstWifiSession?.endpoint || firstWifiSession?.serial;
    if (!endpoint?.includes(':')) return;

    const [ip, port] = endpoint.split(':');
    if (ip) {
      setQuickConnectIp((prev) => prev || ip);
    }
    if (port) {
      setQuickConnectPort((prev) => prev || port);
    }
  }, [snapshot.activeSessions]);

  /**
   * Request the server to stop the ADB daemon and surface the result in the
   * manual status banner.
   */
  const onStopServer = async () => {
    try {
      await postJson('/control/stop', {});
      if (mountedRef.current) showInfo(t('stopServerRequested'));
    } catch (error) {
      if (mountedRef.current) showError(String(error), error, { t });
    }
  };

  /**
   * Request the server to restart the ADB daemon and surface the result in
   * the manual status banner.
   */
  const onRestartServer = async () => {
    try {
      await postJson('/control/restart', {});
      if (mountedRef.current) showInfo(t('restartServerRequested'));
    } catch (error) {
      if (mountedRef.current) showError(String(error), error, { t });
    }
  };

  /**
   * Request the server to download and install ADB platform-tools from Google's
   * official servers, then start the ADB daemon. The result is surfaced via
   * the manual status banner.
   */
  const onDownloadAdb = async () => {
    try {
      setSessionActionInFlight('download-adb');
      const result = await postJson<{ success?: boolean; error?: string; adbPath?: string }>(
        '/control/download-adb',
        {},
      );
      if (mountedRef.current) showSuccess(t('adbDownloaded'));
      void result;
    } catch (error) {
      if (mountedRef.current) showError(String(error), error, { t });
    } finally {
      if (mountedRef.current) setSessionActionInFlight(null);
    }
  };

  /**
   * Request the server to perform a complete shutdown — kills ADB, closes all
   * sockets/servers, and exits the process. The UI will become unresponsive
   * after this call since the server process terminates.
   */
  const onShutdownServer = async () => {
    try {
      setSessionActionInFlight('shutdown');
      if (mountedRef.current) showInfo(t('shutdownRequested'));
      // Use fetch directly — the server will exit and won't send a proper
      // JSON response, so we tolerate any network error.
      try {
        await fetch('/control/shutdown', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: '{}',
        });
      } catch {
        // Expected — the server process exits before responding
      }
    } finally {
      if (mountedRef.current) setSessionActionInFlight(null);
    }
  };

  /**
   * Disconnect a specific session by id. Removes the matching session (and
   * any duplicates sharing its dedup key) from the local snapshot
   * optimistically, then reports the result via the manual status banner.
   *
   * @param sessionId - The id of the session to disconnect.
   */
  const onDisconnectSession = async (sessionId: string) => {
    const actionKey = `disconnect:${sessionId}`;
    setSessionActionInFlight(actionKey);
    try {
      await postJson('/control/session/disconnect', { id: sessionId });
      const removedSession = snapshot.activeSessions.find((session) => session.id === sessionId);
      const removedSessionKey = removedSession ? getSessionDedupKey(removedSession) : null;
      if (mountedRef.current) {
        setSnapshot((prev) => ({
          ...prev,
          activeSessions: prev.activeSessions.filter((session) => {
            if (session.id === sessionId) return false;
            if (removedSessionKey) {
              return getSessionDedupKey(session) !== removedSessionKey;
            }
            return true;
          }),
        }));
        showInfo(t('disconnectSessionRequested'));
      }
    } catch (error) {
      if (mountedRef.current) showError(String(error), error, { t });
    } finally {
      if (mountedRef.current) setSessionActionInFlight(null);
    }
  };

  /**
   * Disconnect a specific AI agent by id. Removes the agent from the local snapshot
   * optimistically, then reports the result via the manual status banner.
   *
   * @param agentId - The id of the agent to disconnect.
   */
  const onDisconnectAgent = async (agentId: string) => {
    const actionKey = `disconnect-agent:${agentId}`;
    setSessionActionInFlight(actionKey);
    try {
      await postJson('/control/agent/disconnect', { id: agentId });
      if (mountedRef.current) {
        setSnapshot((prev) => ({
          ...prev,
          aiAgents: prev.aiAgents.filter((agent) => agent.id !== agentId),
        }));
        showInfo(t('disconnectAgentRequested'));
      }
    } catch (error) {
      if (mountedRef.current) showError(String(error), error, { t });
    } finally {
      if (mountedRef.current) setSessionActionInFlight(null);
    }
  };

  /**
   * Reconnect a specific session by id. Optimistically marks the matching
   * session as connected/online in the local snapshot, then reports the
   * result via the manual status banner.
   *
   * @param sessionId - The id of the session to reconnect.
   */
  const onReconnectSession = async (sessionId: string) => {
    const actionKey = `reconnect:${sessionId}`;
    setSessionActionInFlight(actionKey);
    try {
      await postJson('/control/session/reconnect', { id: sessionId });
      if (mountedRef.current) {
        setSnapshot((prev) => ({
          ...prev,
          activeSessions: prev.activeSessions.map((session) =>
            session.id === sessionId ? { ...session, state: 'connected', online: true } : session,
          ),
        }));
        showInfo(t('reconnectSessionRequested'));
      }
    } catch (error) {
      if (mountedRef.current) showError(String(error), error, { t });
    } finally {
      if (mountedRef.current) setSessionActionInFlight(null);
    }
  };

  /**
   * Forcefully kill a specific session by id. Removes the matching session
   * from the local snapshot optimistically, then reports the result via the
   * manual status banner.
   *
   * @param sessionId - The id of the session to kill.
   */
  const onKillSession = async (sessionId: string) => {
    const actionKey = `kill:${sessionId}`;
    setSessionActionInFlight(actionKey);
    try {
      await postJson('/control/session/kill', { id: sessionId });
      if (mountedRef.current) {
        setSnapshot((prev) => ({
          ...prev,
          activeSessions: prev.activeSessions.filter((session) => session.id !== sessionId),
        }));
        showInfo(t('killSessionRequested'));
      }
    } catch (error) {
      if (mountedRef.current) showError(String(error), error, { t });
    } finally {
      if (mountedRef.current) setSessionActionInFlight(null);
    }
  };

  /**
   * Forcefully kill a session AND mark it as manually disconnected so the
   * auto-detection loop won't re-add it when the device reappears.
   *
   * @param sessionId - The id of the session to kill permanently.
   */
  const onKillAndNoReconnectSession = async (sessionId: string) => {
    const actionKey = `kill-nr:${sessionId}`;
    setSessionActionInFlight(actionKey);
    // Optimistically mark the session as offline + manually disconnected so
    // the auto-detection loop won't re-add it when the device reappears. The
    // server confirms (or the socket snapshot catches up) regardless.
    if (mountedRef.current) {
      setSnapshot((prev) => ({
        ...prev,
        activeSessions: prev.activeSessions.map((session) =>
          session.id === sessionId
            ? {
                ...session,
                disconnectedManually: true,
                online: false,
                state: session.transport === 'wifi' ? 'pending' : session.state,
              }
            : session,
        ),
      }));
    }
    try {
      await postJson('/control/session/kill-no-reconnect', { id: sessionId });
      if (mountedRef.current) showInfo(t('killAndNoReconnectRequested'));
    } catch (error) {
      // The server may have dropped the HTTP connection (e.g. adb reconnect
      // offline can briefly disrupt the ADB daemon). Revert the optimistic
      // flag so the session isn't stuck in a manually-disconnected state if
      // the kill actually failed.
      if (mountedRef.current) {
        setSnapshot((prev) => ({
          ...prev,
          activeSessions: prev.activeSessions.map((session) =>
            session.id === sessionId ? { ...session, disconnectedManually: false } : session,
          ),
        }));
        showError(String(error), error, { t });
      }
    } finally {
      if (mountedRef.current) setSessionActionInFlight(null);
    }
  };

  /**
   * Trigger a quick reconnect to the endpoint stored in the quick-reconnect
   * IP/port fields, then report the result via the manual status banner.
   */
  const onQuickReconnectEndpoint = async () => {
    const actionKey = 'quick-reconnect-endpoint';
    setSessionActionInFlight(actionKey);
    try {
      await postJson('/control/session/reconnect-endpoint', {
        connectIp: quickConnectIp,
        connectPort: Number(quickConnectPort),
      });
      if (mountedRef.current) showInfo(t('quickReconnectRequested'));
    } catch (error) {
      if (mountedRef.current) showError(String(error), error, { t });
    } finally {
      if (mountedRef.current) setSessionActionInFlight(null);
    }
  };

  return {
    quickConnectIp,
    setQuickConnectIp,
    quickConnectPort,
    setQuickConnectPort,
    sessionActionInFlight,
    onStopServer,
    onRestartServer,
    onDownloadAdb,
    onShutdownServer,
    onDisconnectSession,
    onDisconnectAgent,
    onReconnectSession,
    onKillSession,
    onKillAndNoReconnectSession,
    onQuickReconnectEndpoint,
  };
}
