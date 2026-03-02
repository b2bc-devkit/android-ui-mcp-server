import { useEffect, useMemo, useRef, useState } from 'react';
import { io, Socket } from 'socket.io-client';

type SetupPhase =
  | 'init'
  | 'waiting-choice'
  | 'waiting-pairing-method'
  | 'discovering-pairing-endpoint'
  | 'pairing'
  | 'discovering-connect-endpoint'
  | 'waiting-connect-endpoint'
  | 'waiting-manual-fallback'
  | 'completed'
  | 'timeout'
  | 'error';

type SetupStatusLevel = 'info' | 'warn' | 'error';
type TransportChoice = 'usb' | 'wifi' | null;
type PairingMethodChoice = 'qr' | 'manual' | null;

type Snapshot = {
  phase: SetupPhase;
  statusLevel: SetupStatusLevel;
  statusMessage: string;
  elapsedMs: number;
  timeoutMs: number;
  logs: string[];
  highlightConnectManual: boolean;
  transport: TransportChoice;
  pairingMethod: PairingMethodChoice;
  suggestedConnectAddress?: string;
};

type BootstrapPayload = {
  qrImageDataUrl: string;
  serviceName: string;
  diagnostics: Snapshot;
};

const EMPTY_SNAPSHOT: Snapshot = {
  phase: 'init',
  statusLevel: 'info',
  statusMessage: 'Inicjalizacja...',
  elapsedMs: 0,
  timeoutMs: 180000,
  logs: ['[INFO] Oczekiwanie na status...'],
  highlightConnectManual: false,
  transport: null,
  pairingMethod: null
};

export function App() {
  const [snapshot, setSnapshot] = useState<Snapshot>(EMPTY_SNAPSHOT);
  const [qrImage, setQrImage] = useState('');
  const [serviceName, setServiceName] = useState('');
  const [socketState, setSocketState] = useState<'connecting' | 'connected' | 'error'>('connecting');
  const [leftWidth, setLeftWidth] = useState(58);
  const [pairingIp, setPairingIp] = useState('');
  const [pairingPort, setPairingPort] = useState('');
  const [pairingCode, setPairingCode] = useState('');
  const [connectIp, setConnectIp] = useState('');
  const [connectPort, setConnectPort] = useState('');
  const [manualStatus, setManualStatus] = useState('');
  const [lastPollAt, setLastPollAt] = useState<number | null>(null);
  const consoleRef = useRef<HTMLPreElement | null>(null);
  const resizerRef = useRef<HTMLDivElement | null>(null);
  const isResizing = useRef(false);

  const elapsedSec = Math.max(0, Math.round(snapshot.elapsedMs / 1000));
  const timeoutSec = Math.max(0, Math.round(snapshot.timeoutMs / 1000));

  useEffect(() => {
    const loadBootstrap = async () => {
      try {
        const response = await fetch('/bootstrap', { cache: 'no-store' });
        if (!response.ok) {
          throw new Error(`HTTP ${response.status}`);
        }
        const payload = (await response.json()) as BootstrapPayload;
        setQrImage(payload.qrImageDataUrl);
        setServiceName(payload.serviceName);
        setSnapshot(payload.diagnostics || EMPTY_SNAPSHOT);
      } catch (error) {
        setManualStatus(`Bootstrap error: ${String(error)}`);
      }
    };

    loadBootstrap();
  }, []);

  useEffect(() => {
    const socket: Socket = io({ path: '/socket.io', transports: ['websocket'] });

    socket.on('connect', () => {
      setSocketState('connected');
    });

    socket.on('connect_error', (error) => {
      setSocketState('error');
      setManualStatus(`Socket error: ${error.message}`);
    });

    socket.on('diagnostic-snapshot', (next: Snapshot) => {
      setSnapshot(next);
      setLastPollAt(Date.now());
    });

    socket.on('diagnostic-log', (payload: { line?: string }) => {
      if (!payload?.line) return;
      setSnapshot((prev) => {
        const logs = [...prev.logs, payload.line!].slice(-1000);
        return { ...prev, logs };
      });
    });

    return () => {
      socket.disconnect();
    };
  }, []);

  useEffect(() => {
    if (!consoleRef.current) return;
    consoleRef.current.scrollTop = consoleRef.current.scrollHeight;
  }, [snapshot.logs]);

  useEffect(() => {
    const onMove = (event: MouseEvent) => {
      if (!isResizing.current) return;
      const width = window.innerWidth;
      const next = Math.max(28, Math.min(72, (event.clientX / width) * 100));
      setLeftWidth(next);
    };

    const onUp = () => {
      isResizing.current = false;
    };

    window.addEventListener('mousemove', onMove);
    window.addEventListener('mouseup', onUp);

    return () => {
      window.removeEventListener('mousemove', onMove);
      window.removeEventListener('mouseup', onUp);
    };
  }, []);

  useEffect(() => {
    if (snapshot.suggestedConnectAddress && (!connectIp || !connectPort)) {
      const [ip, port] = snapshot.suggestedConnectAddress.split(':');
      if (ip && !connectIp) setConnectIp(ip);
      if (port && !connectPort) setConnectPort(port);
    }
  }, [snapshot.suggestedConnectAddress, connectIp, connectPort]);

  const visibleSteps = useMemo(() => {
    const steps: string[] = ['step1'];
    if (snapshot.transport === 'usb') {
      steps.push('stepUsb');
    }
    if (snapshot.transport === 'wifi') {
      steps.push('step2Wifi');
      if (snapshot.pairingMethod === 'qr') steps.push('step3Qr');
      if (snapshot.pairingMethod === 'manual') steps.push('step3Manual');
      if (snapshot.pairingMethod) steps.push('step4Connect');
    }
    return steps;
  }, [snapshot.transport, snapshot.pairingMethod]);

  const currentStepIndex = Math.max(1, visibleSteps.length);
  const progressRatio = Math.min(100, Math.round((currentStepIndex / 4) * 100));

  const lastPollText = lastPollAt ? `${Math.max(0, Math.floor((Date.now() - lastPollAt) / 1000))}s temu` : 'nigdy';

  const postJson = async (url: string, payload: unknown) => {
    const response = await fetch(url, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(payload)
    });
    const data = (await response.json()) as { success?: boolean; error?: string };
    if (!response.ok || !data.success) {
      throw new Error(data.error || `Request failed: ${response.status}`);
    }
  };

  const onSelectTransport = async (transport: 'usb' | 'wifi') => {
    setSnapshot((prev) => ({ ...prev, transport }));
    try {
      await postJson('/wizard/transport', { transport });
      setManualStatus(transport === 'usb' ? 'Wybrano USB.' : 'Wybrano WiFi.');
    } catch (error) {
      setManualStatus(String(error));
    }
  };

  const onSelectPairingMethod = async (method: 'qr' | 'manual') => {
    setSnapshot((prev) => ({ ...prev, pairingMethod: method, transport: 'wifi' }));
    try {
      await postJson('/wizard/pairing-method', { method });
      setManualStatus(`Wybrano metodę: ${method.toUpperCase()}.`);
    } catch (error) {
      setManualStatus(String(error));
    }
  };

  const onSubmitManualPair = async () => {
    try {
      await postJson('/wizard/manual-pair', {
        pairingIp,
        pairingPort,
        pairingCode
      });
      setManualStatus('Dane ręczne parowania przyjęte.');
    } catch (error) {
      setManualStatus(String(error));
    }
  };

  const onSubmitConnect = async () => {
    try {
      await postJson('/wizard/connect', {
        connectIp,
        connectPort
      });
      setManualStatus('Dane końcowego połączenia przyjęte.');
    } catch (error) {
      setManualStatus(String(error));
    }
  };

  return (
    <div className="page">
      <div className="card">
        <h1 className="title">Android Debugging — Startup Setup</h1>
        <p className="subtitle">Wizard po lewej, konsola live po prawej (Socket.IO WebSocket)</p>

        <div className="wizard-progress">
          <div className="wizard-progress-row">
            <span>Postęp</span>
            <strong>{currentStepIndex}/4</strong>
          </div>
          <div className="wizard-progress-track">
            <div className="wizard-progress-fill" style={{ width: `${progressRatio}%` }} />
          </div>
        </div>

        <div className="layout">
          <div className="left" style={{ width: `${leftWidth}%` }}>
            <section className={`step ${visibleSteps.includes('step1') ? 'active' : ''}`}>
              <h3 className="step-title">Step 1: Wybierz USB Cable albo WiFi</h3>
              <div className="actions">
                <button className="secondary" onClick={() => onSelectTransport('usb')}>USB Cable</button>
                <button onClick={() => onSelectTransport('wifi')}>WiFi</button>
              </div>
            </section>

            {snapshot.transport === 'usb' && (
              <section className="step active">
                <h3 className="step-title">Step 2 (USB): instrukcja połączenia</h3>
                <p>1) Podłącz telefon kablem USB.<br />2) Włącz USB debugging.<br />3) Potwierdź fingerprint RSA.<br />4) Kliknij USB Cable ponownie, aby kontynuować.</p>
              </section>
            )}

            {snapshot.transport === 'wifi' && (
              <section className="step active">
                <h3 className="step-title">Step 2 (WiFi): wybierz metodę parowania</h3>
                <div className="actions">
                  <button onClick={() => onSelectPairingMethod('qr')}>Kod QR</button>
                  <button className="secondary" onClick={() => onSelectPairingMethod('manual')}>Ręczna</button>
                </div>
              </section>
            )}

            {snapshot.transport === 'wifi' && snapshot.pairingMethod === 'qr' && (
              <section className="step active">
                <h3 className="step-title">Step 3 (QR): zeskanuj kod i czekaj</h3>
                {qrImage ? <img className="qr" src={qrImage} alt="ADB WiFi Pairing QR" /> : <p>Ładowanie kodu QR...</p>}
                <p>Service name (QR): <code>{serviceName || '-'}</code></p>
              </section>
            )}

            {snapshot.transport === 'wifi' && snapshot.pairingMethod === 'manual' && (
              <section className="step active">
                <h3 className="step-title">Step 3 (Ręczna): IP, PORT i KOD</h3>
                <div className="field-grid">
                  <div className="field">
                    <label>IP</label>
                    <input value={pairingIp} onChange={(e) => setPairingIp(e.target.value)} placeholder="np. 192.168.1.17" />
                  </div>
                  <div className="field">
                    <label>PORT</label>
                    <input value={pairingPort} onChange={(e) => setPairingPort(e.target.value)} placeholder="np. 39483" />
                  </div>
                  <div className="field full">
                    <label>KOD</label>
                    <input value={pairingCode} onChange={(e) => setPairingCode(e.target.value)} placeholder="np. 466476" />
                  </div>
                </div>
                <div className="actions">
                  <button onClick={onSubmitManualPair}>Paruj ręcznie</button>
                </div>
              </section>
            )}

            {snapshot.transport === 'wifi' && snapshot.pairingMethod && (
              <section className="step active">
                <h3 className="step-title">Step 4: końcowe IP i PORT połączenia</h3>
                <div className="field-grid">
                  <div className="field">
                    <label>Connect IP</label>
                    <input value={connectIp} onChange={(e) => setConnectIp(e.target.value)} placeholder="np. 192.168.1.17" />
                  </div>
                  <div className="field">
                    <label>Connect PORT</label>
                    <input value={connectPort} onChange={(e) => setConnectPort(e.target.value)} placeholder="np. 41103" />
                  </div>
                </div>
                <div className="actions">
                  <button onClick={onSubmitConnect}>Użyj wartości connect</button>
                </div>
              </section>
            )}

            <p className="status">{manualStatus}</p>
          </div>

          <div
            ref={resizerRef}
            className="resizer"
            onMouseDown={() => {
              isResizing.current = true;
            }}
          />

          <div className="right" style={{ width: `${100 - leftWidth}%` }}>
            <div className="diag">
              <div className="diag-head">
                <strong>Diagnostyka procesu łączenia</strong>
                <span className="badge">{snapshot.statusLevel.toUpperCase()}</span>
                <span>Faza: {snapshot.phase}</span>
                <span>Czas: {elapsedSec}s</span>
                <span>Timeout: {timeoutSec}s</span>
                <span>Ostatni udany poll: {lastPollText}</span>
                <span>Socket: {socketState}</span>
              </div>
              <div>{snapshot.statusMessage}</div>
              <pre ref={consoleRef} className="console">{snapshot.logs.join('\n')}</pre>
            </div>
          </div>
        </div>
      </div>
    </div>
  );
}
