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
 * @param setQrImage - Setter for the QR image data URL (regenerate-QR response).
 * @param setServiceName - Setter for the mDNS service name (regenerate-QR response).
 * @returns An object containing the wizard form state, setters, the
 *   `autoSubmittedConnectEndpointRef` ref, and the async API handlers.
 */

import { useEffect, useMemo, useRef, useState } from 'react';
import { nativeClient } from '../nativeClient.js';
import type { Snapshot } from '../types.js';
import { getSessionDedupKey } from '../utils/sessionHelpers.js';

const LEADING_SLASH_RE = /^\//;

/**
 * Shared notification key for wizard step errors: a new error replaces the
 * previous one instead of stacking, and a later success dismisses it — a
 * resolved problem never lingers next to the success message.
 */
const WIZARD_ERROR_KEY = 'wizard-action-error';

/** POST a JSON body to the given wizard endpoint and return the parsed response. */
const postJson = async (url: string, body: Record<string, unknown>) => {
  const operation = url.replace(LEADING_SLASH_RE, '').replaceAll('/', '.').replaceAll('-', '_');
  return nativeClient.command(operation, body);
};

/** Response payload of `wizard.regenerate_qr`. */
interface RegenerateQrResponse {
  qrImageDataUrl?: string;
  serviceName?: string;
}

export function useWizard(
  snapshot: Snapshot,
  t: (key: string) => string,
  setSnapshot: React.Dispatch<React.SetStateAction<Snapshot>>,
  showError: (
    title: string,
    details?: string | Error | unknown,
    options?: { t?: (key: string) => string; transient?: boolean; key?: string },
  ) => void,
  showSuccess: (title: string) => void,
  showInfo: (title: string) => void,
  setQrImage: (value: string) => void,
  setServiceName: (value: string) => void,
  dismissError?: (key: string) => void,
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
  /**
   * Key of the wizard action currently in flight (`'transport'` /
   * `'pairing-method'` / `'manual-pair'` / `'connect'` / `'usb-connect'` /
   * `'regenerate-qr'`), or null when idle. Step buttons show a spinner
   * while their own action is in flight and stay disabled while any
   * action is in flight, so a slow request can't be submitted twice.
   */
  wizardActionInFlight: string | null;
  onSelectTransport: (transport: 'usb' | 'wifi') => Promise<void>;
  onSelectPairingMethod: (method: 'qr' | 'manual' | 'skip') => Promise<void>;
  onSubmitManualPair: () => Promise<void>;
  onSubmitConnect: () => Promise<void>;
  onSubmitUsbConnect: () => Promise<void>;
  onRegenerateQr: () => Promise<void>;
} {
  const [pairingIp, setPairingIp] = useState('');
  const [pairingPort, setPairingPort] = useState('');
  const [pairingCode, setPairingCode] = useState('');
  const [connectIp, setConnectIp] = useState('');
  const [connectPort, setConnectPort] = useState('');
  const [wizardActionInFlight, setWizardActionInFlight] = useState<string | null>(null);

  const autoSubmittedConnectEndpointRef = useRef<string | null>(null);
  const lastAppliedPairingEndpointRef = useRef<string | null>(null);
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
  // state via REST calls and rely on the channel/polling snapshot stream.
  void setSnapshot;

  /**
   * Submit the transport choice (USB or WiFi) to the wizard.
   *
   * On success the manual status is cleared; on failure the error message is
   * surfaced via `manualStatus`.
   *
   * @param transport - The selected transport: `'usb'` or `'wifi'`.
   */
  const onSelectTransport = async (transport: 'usb' | 'wifi') => {
    setWizardActionInFlight('transport');
    try {
      await postJson('/wizard/transport', { transport });
    } catch (error) {
      if (mountedRef.current) showError(String(error), error, { t });
    } finally {
      if (mountedRef.current) setWizardActionInFlight(null);
    }
  };

  /**
   * Submit the pairing method choice (QR code or manual entry) to the wizard.
   *
   * On success the manual status is cleared; on failure the error message is
   * surfaced via `manualStatus`.
   *
   * @param method - The selected pairing method: `'qr'`, `'manual'` or
   *   `'skip'` (already-paired device — straight to the connect step).
   */
  const onSelectPairingMethod = async (method: 'qr' | 'manual' | 'skip') => {
    setWizardActionInFlight('pairing-method');
    try {
      await postJson('/wizard/pairing-method', { method });
    } catch (error) {
      if (mountedRef.current) showError(String(error), error, { t });
    } finally {
      if (mountedRef.current) setWizardActionInFlight(null);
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
    setWizardActionInFlight('manual-pair');
    try {
      await postJson('/wizard/pair-manual', {
        pairingIp,
        pairingPort: Number(pairingPort),
        pairingCode,
      });
      if (mountedRef.current) {
        dismissError?.(WIZARD_ERROR_KEY);
        showSuccess(t('statusManualAccepted'));
      }
    } catch (error) {
      if (mountedRef.current)
        showError(String(error), error, { t, transient: true, key: WIZARD_ERROR_KEY });
    } finally {
      if (mountedRef.current) setWizardActionInFlight(null);
    }
  };

  /**
   * Submit the connect endpoint (IP and port) to the wizard.
   *
   * On success a localized "accepted" message is shown; on failure the error
   * message is surfaced via `manualStatus`.
   */
  const onSubmitConnect = async () => {
    setWizardActionInFlight('connect');
    try {
      await postJson('/wizard/connect', { connectIp, connectPort: Number(connectPort) });
      if (mountedRef.current) {
        dismissError?.(WIZARD_ERROR_KEY);
        showSuccess(t('statusConnectAccepted'));
      }
    } catch (error) {
      if (mountedRef.current)
        showError(String(error), error, { t, transient: true, key: WIZARD_ERROR_KEY });
    } finally {
      if (mountedRef.current) setWizardActionInFlight(null);
    }
  };

  /**
   * Request a USB connect via the wizard.
   *
   * On success a localized "requested" message is shown; on failure the error
   * message is surfaced via `manualStatus`.
   */
  const onSubmitUsbConnect = async () => {
    setWizardActionInFlight('usb-connect');
    try {
      await postJson('/wizard/usb-connect', {});
      if (mountedRef.current) showInfo(t('logUsbConnectRequested'));
    } catch (error) {
      if (mountedRef.current) showError(String(error), error, { t });
    } finally {
      if (mountedRef.current) setWizardActionInFlight(null);
    }
  };

  /**
   * Regenerate the QR pairing code on demand.
   *
   * The backend mints fresh credentials, restarts the mDNS pairing watcher
   * under the new service name and returns the new QR image + service name
   * in the response — applied directly so the code updates without waiting
   * for a bootstrap re-fetch.
   */
  const onRegenerateQr = async () => {
    setWizardActionInFlight('regenerate-qr');
    try {
      const res = (await postJson('/wizard/regenerate-qr', {})) as RegenerateQrResponse;
      if (mountedRef.current) {
        if (res.qrImageDataUrl) setQrImage(res.qrImageDataUrl);
        if (res.serviceName) setServiceName(res.serviceName);
      }
    } catch (error) {
      if (mountedRef.current) showError(String(error), error, { t });
    } finally {
      if (mountedRef.current) setWizardActionInFlight(null);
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

    // The auto-submitted endpoint is authoritative for the in-flight attempt:
    // reflect exactly what was sent so a later inline retry uses the same values.
    setConnectIp(ip);
    setConnectPort(port);

    let active = true;
    void postJson('/wizard/connect', { connectIp: ip, connectPort: Number(port) })
      .then(() => {
        if (!active) return;
        dismissError?.(WIZARD_ERROR_KEY);
        showSuccess(t('statusConnectAccepted'));
      })
      .catch((error) => {
        if (!active) return;
        autoSubmittedConnectEndpointRef.current = null;
        showError(String(error), error, { t, transient: true, key: WIZARD_ERROR_KEY });
      });

    return () => {
      active = false;
    };
  }, [
    snapshot.transport,
    snapshot.phase,
    snapshot.suggestedConnectAddress,
    t,
    showError,
    showSuccess,
    dismissError,
  ]);

  // Auto-fill the pairing IP/port when mDNS discovers the phone's
  // `_adb-tls-pairing` endpoint — the advertised port changes every time
  // the pairing dialog is reopened, so each fresh suggestion wins. The
  // 6-digit code still has to be typed by hand. Applied once per unique
  // `ip:port` so repeated snapshot updates don't clobber manual edits.
  useEffect(() => {
    if (snapshot.transport !== 'wifi') return;
    if (snapshot.phase !== 'pairing') return;
    if (snapshot.pairingMethod !== 'manual') return;

    const suggestedAddress = snapshot.suggestedPairingAddress?.trim();
    if (!suggestedAddress?.includes(':')) return;

    const [ip, port] = suggestedAddress.split(':');
    if (!ip || !port) return;

    const endpointKey = `${ip}:${port}`;
    if (lastAppliedPairingEndpointRef.current === endpointKey) return;
    lastAppliedPairingEndpointRef.current = endpointKey;

    setPairingIp(ip);
    setPairingPort(port);
  }, [
    snapshot.transport,
    snapshot.phase,
    snapshot.pairingMethod,
    snapshot.suggestedPairingAddress,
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
        .toSorted()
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
    lastAppliedPairingEndpointRef.current = null;

    let active = true;
    void postJson('/wizard/reset', {}).catch((error) => {
      if (!active) return;
      wizardAutoResetSessionRef.current = null;
      showError(String(error), error, { t });
    });

    return () => {
      active = false;
    };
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
    wizardActionInFlight,
    onSelectTransport,
    onSelectPairingMethod,
    onSubmitManualPair,
    onSubmitConnect,
    onSubmitUsbConnect,
    onRegenerateQr,
  };
}
