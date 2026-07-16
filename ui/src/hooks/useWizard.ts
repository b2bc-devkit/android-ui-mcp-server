/**
 * React hook that encapsulates all setup-wizard state and handlers for the
 * admin UI.
 *
 * The wizard guides the user through pairing and connecting an Android device
 * (over WiFi or USB). This hook owns the local form state (pairing IP/port/code,
 * connect IP/port, manual status message, and the "setup completed" banner
 * visibility) plus the async handlers that POST to the wizard REST endpoints.
 *
 * Two automatic side-effects are driven by the incoming {@link Snapshot}:
 *
 * 1. **Auto-submit connect endpoint** — when the wizard reaches the
 *    `'waiting-connect-endpoint'` phase over WiFi and the server has suggested
 *    a connect address, the endpoint is submitted automatically (once per
 *    endpoint key, tracked via {@link autoSubmittedConnectEndpointRef}).
 * 2. **Auto-reset wizard** — once a wizard-sourced session reaches the
 *    `'connected'` state and the wizard phase becomes `'completed'` or
 *    `'finished'`, the local form state is cleared, the "setup completed"
 *    banner is shown, and a `POST /wizard/reset` is issued (once per session
 *    key, tracked via {@link wizardAutoResetSessionRef}).
 *
 * @param snapshot - The latest normalized diagnostic snapshot from the server.
 * @param t - Translation function used for human-readable status messages.
 * @param setSnapshot - Setter for the snapshot state (currently unused by this
 *   hook but accepted to keep the wiring symmetric with other hooks).
 * @returns An object containing the wizard form state, setters, the
 *   `autoSubmittedConnectEndpointRef` ref, and the async API handlers.
 */

import { useEffect, useMemo, useRef, useState } from 'react';
import type { Snapshot } from '../types.js';
import { getSessionDedupKey } from '../utils/sessionHelpers.js';

export function useWizard(
  snapshot: Snapshot,
  t: (key: string) => string,
  setSnapshot: React.Dispatch<React.SetStateAction<Snapshot>>,
  showError: (
    title: string,
    details?: string | Error | unknown,
    options?: { t?: (key: string) => string },
  ) => void,
  showSuccess: (title: string) => void,
  showInfo: (title: string) => void,
): {
  pairingIp: string;
  setPairingIp: React.Dispatch<React.SetStateAction<string>>;
  pairingPort: string;
  setPairingPort: React.Dispatch<React.SetStateAction<string>>;
  pairingCode: string;
  setPairingCode: React.Dispatch<React.SetStateAction<string>>;
  connectIp: string;
  setConnectIp: React.Dispatch<React.SetStateAction<string>>;
  connectPort: string;
  setConnectPort: React.Dispatch<React.SetStateAction<string>>;
  autoSubmittedConnectEndpointRef: React.RefObject<string | null>;
  onSelectTransport: (transport: 'usb' | 'wifi') => Promise<void>;
  onSelectPairingMethod: (method: 'qr' | 'manual') => Promise<void>;
  onSubmitManualPair: () => Promise<void>;
  onSubmitConnect: () => Promise<void>;
  onSubmitUsbConnect: () => Promise<void>;
} {
  const [pairingIp, setPairingIp] = useState('');
  const [pairingPort, setPairingPort] = useState('');
  const [pairingCode, setPairingCode] = useState('');
  const [connectIp, setConnectIp] = useState('');
  const [connectPort, setConnectPort] = useState('');

  const autoSubmittedConnectEndpointRef = useRef<string | null>(null);
  const wizardAutoResetSessionRef = useRef<string | null>(null);
  const mountedRef = useRef(true);
  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
    };
  }, []);

  // The setSnapshot parameter is accepted for API symmetry with other hooks.
  // It is intentionally not invoked here; the wizard handlers update server
  // state via REST calls and rely on the socket/polling snapshot stream.
  void setSnapshot;

  /**
   * POST a JSON body to the given wizard endpoint and return the parsed
   * response. Throws when the HTTP status is not ok or the server reports
   * `success: false`.
   *
   * @param url - The wizard REST endpoint (e.g. `/wizard/transport`).
   * @param body - The JSON-serializable request payload.
   * @returns The parsed response data on success.
   */
  const postJson = async (url: string, body: Record<string, unknown>) => {
    const response = await fetch(url, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(body),
    });
    const data = (await response.json()) as { success?: boolean; error?: string };
    if (!response.ok || !data.success) {
      throw new Error(data.error || `Request failed: ${response.status}`);
    }
    return data;
  };

  /**
   * Submit the transport choice (USB or WiFi) to the wizard.
   *
   * On success the manual status is cleared; on failure the error message is
   * surfaced via `manualStatus`.
   *
   * @param transport - The selected transport: `'usb'` or `'wifi'`.
   */
  const onSelectTransport = async (transport: 'usb' | 'wifi') => {
    try {
      await postJson('/wizard/transport', { transport });
    } catch (error) {
      if (mountedRef.current) showError(String(error), error, { t });
    }
  };

  /**
   * Submit the pairing method choice (QR code or manual entry) to the wizard.
   *
   * On success the manual status is cleared; on failure the error message is
   * surfaced via `manualStatus`.
   *
   * @param method - The selected pairing method: `'qr'` or `'manual'`.
   */
  const onSelectPairingMethod = async (method: 'qr' | 'manual') => {
    try {
      await postJson('/wizard/pairing-method', { method });
    } catch (error) {
      if (mountedRef.current) showError(String(error), error, { t });
    }
  };

  /**
   * Submit the manually-entered pairing credentials (IP, port, and code) to the
   * wizard.
   *
   * On success a localized "accepted" message is shown; on failure the error
   * message is surfaced via `manualStatus`.
   */
  const onSubmitManualPair = async () => {
    try {
      await postJson('/wizard/pair-manual', {
        pairingIp,
        pairingPort: Number(pairingPort),
        pairingCode,
      });
      if (mountedRef.current) showSuccess(t('statusManualAccepted'));
    } catch (error) {
      if (mountedRef.current) showError(String(error), error, { t });
    }
  };

  /**
   * Submit the connect endpoint (IP and port) to the wizard.
   *
   * On success a localized "accepted" message is shown; on failure the error
   * message is surfaced via `manualStatus`.
   */
  const onSubmitConnect = async () => {
    try {
      await postJson('/wizard/connect', { connectIp, connectPort: Number(connectPort) });
      if (mountedRef.current) showSuccess(t('statusConnectAccepted'));
    } catch (error) {
      if (mountedRef.current) showError(String(error), error, { t });
    }
  };

  /**
   * Request a USB connect via the wizard.
   *
   * On success a localized "requested" message is shown; on failure the error
   * message is surfaced via `manualStatus`.
   */
  const onSubmitUsbConnect = async () => {
    try {
      await postJson('/wizard/usb-connect', {});
      if (mountedRef.current) showInfo(t('logUsbConnectRequested'));
    } catch (error) {
      if (mountedRef.current) showError(String(error), error, { t });
    }
  };

  // Auto-submit the suggested connect endpoint once the wizard reaches the
  // waiting-connect-endpoint phase over WiFi. The endpoint is submitted only
  // once per unique `ip:port` key (tracked in
  // `autoSubmittedConnectEndpointRef`) to avoid duplicate POSTs when the
  // snapshot updates. On failure the ref is cleared so a retry is possible.
  useEffect(() => {
    if (snapshot.transport !== 'wifi') return;
    if (snapshot.phase !== 'waiting-connect-endpoint') return;

    const suggestedAddress = snapshot.suggestedConnectAddress?.trim();
    if (!suggestedAddress?.includes(':')) return;

    const [ip, port] = suggestedAddress.split(':');
    if (!ip || !port) return;

    const endpointKey = `${ip}:${port}`;
    if (autoSubmittedConnectEndpointRef.current === endpointKey) return;

    autoSubmittedConnectEndpointRef.current = endpointKey;

    setConnectIp((prev) => prev || ip);
    setConnectPort((prev) => prev || port);

    const abortController = new AbortController();
    void (async () => {
      try {
        const response = await fetch('/wizard/connect', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({ connectIp: ip, connectPort: Number(port) }),
          signal: abortController.signal,
        });

        const data = (await response.json()) as { success?: boolean; error?: string };
        if (!response.ok || !data.success) {
          throw new Error(data.error || `Request failed: ${response.status}`);
        }

        showSuccess(t('statusConnectAccepted'));
      } catch (error) {
        if (error instanceof DOMException && error.name === 'AbortError') return;
        autoSubmittedConnectEndpointRef.current = null;
        showError(String(error), error, { t });
      }
    })();

    return () => abortController.abort();
  }, [
    snapshot.transport,
    snapshot.phase,
    snapshot.suggestedConnectAddress,
    t,
    showError,
    showSuccess,
  ]);

  // Dedup key for all wizard-sourced, connected, online sessions. Used to
  // detect when a new session has finished connecting so the wizard can be
  // auto-reset exactly once per session set.
  const connectedWizardSessionKey = useMemo(
    () =>
      snapshot.activeSessions
        .filter(
          (session) =>
            session.source === 'wizard' &&
            session.state === 'connected' &&
            session.online !== false,
        )
        .map((session) => getSessionDedupKey(session))
        .sort()
        .join('|'),
    [snapshot.activeSessions],
  );

  // Auto-reset the wizard once a wizard-sourced session is connected and the
  // wizard phase reaches 'completed' or 'finished'. The reset is performed only
  // once per `connectedWizardSessionKey` (tracked in
  // `wizardAutoResetSessionRef`): local form state is cleared, the "setup
  // completed" banner is shown, and a `POST /wizard/reset` is issued. On
  // failure the ref is cleared so a retry is possible.
  useEffect(() => {
    const shouldAutoResetWizard =
      Boolean(connectedWizardSessionKey) &&
      (snapshot.phase === 'completed' || snapshot.phase === 'finished');

    if (!shouldAutoResetWizard) {
      return;
    }

    if (wizardAutoResetSessionRef.current === connectedWizardSessionKey) {
      return;
    }

    wizardAutoResetSessionRef.current = connectedWizardSessionKey;
    setPairingIp('');
    setPairingPort('');
    setPairingCode('');
    setConnectIp('');
    setConnectPort('');
    autoSubmittedConnectEndpointRef.current = null;

    const abortController = new AbortController();
    void (async () => {
      try {
        const response = await fetch('/wizard/reset', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({}),
          signal: abortController.signal,
        });

        const data = (await response.json()) as { success?: boolean; error?: string };
        if (!response.ok || !data.success) {
          throw new Error(data.error || `Request failed: ${response.status}`);
        }
      } catch (error) {
        if (error instanceof DOMException && error.name === 'AbortError') return;
        wizardAutoResetSessionRef.current = null;
        showError(String(error), error, { t });
      }
    })();

    return () => abortController.abort();
  }, [connectedWizardSessionKey, snapshot.phase, showError, t]);

  return {
    pairingIp,
    setPairingIp,
    pairingPort,
    setPairingPort,
    pairingCode,
    setPairingCode,
    connectIp,
    setConnectIp,
    connectPort,
    setConnectPort,
    autoSubmittedConnectEndpointRef,
    onSelectTransport,
    onSelectPairingMethod,
    onSubmitManualPair,
    onSubmitConnect,
    onSubmitUsbConnect,
  };
}
