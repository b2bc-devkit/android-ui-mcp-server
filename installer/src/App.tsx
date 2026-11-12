import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { open } from '@tauri-apps/plugin-dialog';
import { useCallback, useEffect, useRef, useState } from 'react';
import SimpleBar from 'simplebar-react';
import type SimpleBarCore from 'simplebar-core';
import '@vscode/codicons/dist/codicon.css';


interface McpClient {
  id: string;
  display_name: string;
  installed: boolean;
}

interface ProgressEvent {
  phase: string;
  percent: number;
  message: string;
  error?: boolean;
}

type InstallScope = 'currentUser' | 'allUsers';
type Step = 'welcome' | 'mcp-clients' | 'adb-check' | 'path' | 'progress' | 'finish';

interface InstallRequest {
  path: string;
  mcpClientIds: string[];
  launchAfter: boolean;
  scope: InstallScope;
}

interface InstallerContext {
  currentUserPath: string;
  allUsersPath: string;
  isElevated: boolean;
  cleanupRequiresElevation: boolean;
  resumeRequest: InstallRequest | null;
}

interface AdbCheckResult {
  found: boolean;
  path: string | null;
  downloadPath: string | null;
  installMethod: string | null;
}

interface AdbInstallProgress {
  stage: string;
  percent: number;
  message: string;
}

const STEP_FLOW: { id: Step; label: string }[] = [
  { id: 'welcome', label: 'Welcome' },
  { id: 'mcp-clients', label: 'AI tools' },
  { id: 'adb-check', label: 'ADB' },
  { id: 'path', label: 'Location' },
  { id: 'progress', label: 'Install' },
];

const PANEL_TITLES: Record<Step, string> = {
  welcome: 'Welcome',
  'mcp-clients': 'Configure AI tools & IDEs',
  'adb-check': 'Android Debug Bridge',
  path: 'Install location',
  progress: 'Installing',
  finish: 'Installation complete',
};

export default function App() {
  const [step, setStep] = useState<Step>('welcome');
  const [context, setContext] = useState<InstallerContext | null>(null);
  const [scope, setScope] = useState<InstallScope>('currentUser');
  const [mcpClients, setMcpClients] = useState<McpClient[]>([]);
  const [selectedClients, setSelectedClients] = useState<Set<string>>(new Set());
  const [installPath, setInstallPath] = useState('');
  const [progress, setProgress] = useState<ProgressEvent | null>(null);
  const [logLines, setLogLines] = useState<string[]>([]);
  const [launchOnFinish, setLaunchOnFinish] = useState(true);
  const [installError, setInstallError] = useState<string | null>(null);
  const [loadingClients, setLoadingClients] = useState(false);
  const [adbCheck, setAdbCheck] = useState<AdbCheckResult | null>(null);
  const [adbInstalling, setAdbInstalling] = useState(false);
  const [adbInstallError, setAdbInstallError] = useState<string | null>(null);
  const [adbInstallProgress, setAdbInstallProgress] = useState<AdbInstallProgress | null>(null);

  const executeInstall = useCallback(async (request: InstallRequest) => {
    setLogLines([]);
    setInstallError(null);
    setProgress(null);
    setStep('progress');
    try {
      await invoke('start_install', { request });
      setStep('finish');
    } catch (error) {
      const message = typeof error === 'string' ? error : String(error);
      setInstallError(message);
      setLogLines((previous) => [...previous, `[ERROR] ${message}`]);
    }
  }, []);

  useEffect(() => {
    let unlisten: UnlistenFn | undefined;
    let cancelled = false;
    const initialize = async () => {
      unlisten = await listen<ProgressEvent>('install-progress', (event) => {
        const data = event.payload;
        setProgress(data);
        if (data.message) {
          setLogLines((previous) => [
            ...previous,
            `${data.error ? '[ERROR] ' : ''}${data.message}`,
          ]);
        }
      });
      const installerContext = await invoke<InstallerContext>('get_installer_context');
      if (cancelled) return;
      setContext(installerContext);
      setInstallPath(installerContext.currentUserPath);
      if (installerContext.resumeRequest) {
        const request = installerContext.resumeRequest;
        setScope(request.scope);
        setInstallPath(request.path);
        setSelectedClients(new Set(request.mcpClientIds));
        setLaunchOnFinish(request.launchAfter);
        await executeInstall(request);
      }
    };
    void initialize().catch((error) => setInstallError(String(error)));
    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, [executeInstall]);

  useEffect(() => {
    if (step !== 'mcp-clients') return;
    setLoadingClients(true);
    void invoke<McpClient[]>('detect_mcp_clients')
      .then((clients) => {
        setMcpClients(clients);
        setSelectedClients(new Set(clients.filter((client) => client.installed).map((client) => client.id)));
      })
      .catch(() => setMcpClients([]))
      .finally(() => setLoadingClients(false));
  }, [step]);

  // Check ADB availability when entering the adb-check step.
  useEffect(() => {
    if (step !== 'adb-check') return;
    setAdbInstallError(null);
    void invoke<AdbCheckResult>('check_adb')
      .then((result) => setAdbCheck(result))
      .catch((error) => setAdbInstallError(String(error)));
  }, [step]);

  // Listen for ADB install progress events.
  useEffect(() => {
    if (!adbInstalling) return;
    let unlisten: UnlistenFn | undefined;
    void listen<AdbInstallProgress>('adb-install-progress', (event) => {
      const data = event.payload;
      setAdbInstallProgress(data);
      if (data.stage === 'done') {
        setAdbInstalling(false);
        // Re-check ADB after install.
        void invoke<AdbCheckResult>('check_adb')
          .then((result) => setAdbCheck(result))
          .catch(() => {});
      } else if (data.stage === 'error') {
        setAdbInstalling(false);
        setAdbInstallError(data.message);
      }
    }).then((fn) => { unlisten = fn; });
    return () => { unlisten?.(); };
  }, [adbInstalling]);

  const handleInstallAdb = useCallback(async () => {
    setAdbInstalling(true);
    setAdbInstallError(null);
    setAdbInstallProgress(null);
    try {
      await invoke<string>('install_adb');
    } catch (error) {
      setAdbInstalling(false);
      setAdbInstallError(typeof error === 'string' ? error : String(error));
    }
  }, []);

  const startInstall = useCallback(async () => {
    if (!context) return;
    const request: InstallRequest = {
      path: installPath,
      mcpClientIds: Array.from(selectedClients),
      launchAfter: launchOnFinish,
      scope,
    };
    const needsElevation =
      !context.isElevated && (scope === 'allUsers' || context.cleanupRequiresElevation);
    if (needsElevation) {
      try {
        await invoke('relaunch_elevated', { request });
      } catch (error) {
        setInstallError(typeof error === 'string' ? error : String(error));
      }
      return;
    }
    await executeInstall(request);
  }, [context, executeInstall, installPath, launchOnFinish, scope, selectedClients]);

  const browsePath = async () => {
    try {
      const selected = await open({ directory: true, multiple: false, defaultPath: installPath });
      if (typeof selected === 'string') setInstallPath(selected);
    } catch {
      // Dialog was cancelled or failed — silently ignore
    }
  };

  const changeScope = (nextScope: InstallScope) => {
    setScope(nextScope);
    if (context) {
      setInstallPath(nextScope === 'allUsers' ? context.allUsersPath : context.currentUserPath);
    }
  };

  const toggleClient = (id: string) => {
    setSelectedClients((previous) => {
      const next = new Set(previous);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  };

  const goBack = () => {
    setStep(
      step === 'path' ? 'adb-check' : step === 'adb-check' ? 'mcp-clients' : 'welcome',
    );
  };

  const finish = () => {
    const close = () => {
      void invoke('close_app').catch((error) => {
        console.error('Failed to close app:', error);
      });
    };
    if (launchOnFinish) {
      void invoke('launch_app', { installPath })
        .catch((error) => {
          console.error('Failed to launch app:', error);
        })
        .finally(close);
    } else {
      close();
    }
  };

  const flowIndex = STEP_FLOW.findIndex((item) => item.id === step);
  const stepperIndex = step === 'finish' ? STEP_FLOW.length : flowIndex;
  const showBack = step === 'mcp-clients' || step === 'adb-check' || step === 'path';

  return (
    <div className="installer-root">
      <nav className="stepper">
        {STEP_FLOW.map((item, index) => (
          <div className="stepper-item-wrap" key={item.id} style={{ display: 'contents' }}>
            <div
              className={`stepper-item ${
                index === stepperIndex ? 'active' : index < stepperIndex ? 'done' : ''
              }`}
            >
              <span className="stepper-dot">
                {index < stepperIndex ? <span className="codicon codicon-check" /> : index + 1}
              </span>
              <span className="stepper-label">{item.label}</span>
            </div>
            {index < STEP_FLOW.length - 1 && <span className="stepper-connector" />}
          </div>
        ))}
      </nav>

      <main className="wizard-body">
        <section className="panel">
          <div className="panel-header">
            <span className="panel-title">{PANEL_TITLES[step]}</span>
          </div>
          <div className="panel-body">
            {step === 'welcome' && <WelcomeStep />}
            {step === 'mcp-clients' && (
              <McpClientsStep
                clients={mcpClients}
                selected={selectedClients}
                onToggle={toggleClient}
                loading={loadingClients}
              />
            )}
            {step === 'adb-check' && (
              <AdbCheckStep
                adbCheck={adbCheck}
                installing={adbInstalling}
                installProgress={adbInstallProgress}
                error={adbInstallError}
                onInstall={handleInstallAdb}
              />
            )}
            {step === 'path' && (
              <PathStep
                path={installPath}
                scope={scope}
                elevated={context?.isElevated ?? false}
                onChange={setInstallPath}
                onScopeChange={changeScope}
                onBrowse={browsePath}
              />
            )}
            {step === 'progress' && (
              <ProgressStep progress={progress} logLines={logLines} error={installError} />
            )}
            {step === 'finish' && (
              <FinishStep launchOnFinish={launchOnFinish} onToggleLaunch={setLaunchOnFinish} />
            )}
          </div>
        </section>
      </main>

      <footer className="statusbar">
        <span className="statusbar-hint">
          {step === 'finish'
            ? 'Done'
            : `Step ${Math.min(stepperIndex + 1, STEP_FLOW.length)} of ${STEP_FLOW.length}`}
        </span>
        <span className="statusbar-badge">Setup v3.0.0</span>
        <div className="statusbar-actions">
          {showBack && (
            <button type="button" className="btn" onClick={goBack}>
              Back
            </button>
          )}
          {step === 'welcome' && (
            <button type="button" className="btn btn-primary" onClick={() => setStep('mcp-clients')}>
              Next
            </button>
          )}
          {step === 'mcp-clients' && (
            <button type="button" className="btn btn-primary" onClick={() => setStep('adb-check')}>
              Next
            </button>
          )}
          {step === 'adb-check' && (
            <button type="button" className="btn btn-primary" onClick={() => setStep('path')}>
              Next
            </button>
          )}
          {step === 'path' && (
            <button type="button" className="btn btn-primary" onClick={() => void startInstall()}>
              {scope === 'allUsers' && !context?.isElevated ? 'Install as administrator' : 'Install'}
            </button>
          )}
          {step === 'finish' && (
            <button type="button" className="btn btn-primary" onClick={finish}>
              Finish
            </button>
          )}
        </div>
      </footer>
    </div>
  );
}

function WelcomeStep() {
  return (
    <div>
      <p className="step-desc">
        Welcome to the <strong>Android UI MCP Server</strong> installer.
      </p>
      <p className="step-desc">This setup wizard will:</p>
      <ul className="step-list">
        <li>Install the Android UI MCP Server application</li>
        <li>Configure your AI tools and IDEs to use the MCP server</li>
        <li>Create desktop and Start Menu shortcuts</li>
      </ul>
    </div>
  );
}

function AdbCheckStep({
  adbCheck,
  installing,
  installProgress,
  error,
  onInstall,
}: {
  adbCheck: AdbCheckResult | null;
  installing: boolean;
  installProgress: AdbInstallProgress | null;
  error: string | null;
  onInstall: () => void;
}) {
  const stageLabel =
    installProgress?.stage === 'installing'
      ? 'Installing...'
      : installProgress?.stage === 'extracting'
        ? 'Extracting...'
        : 'Downloading...';
  if (!adbCheck && !error) {
    return <p className="step-desc">Checking for ADB...</p>;
  }

  return (
    <div>
      <p className="step-desc">
        <strong>ADB (Android Debug Bridge)</strong> is required to communicate with Android devices.
      </p>

      {adbCheck?.found ? (
        <div className="alert is-success">
          <span className="codicon codicon-check" />
          <div>
            <div className="alert-title">ADB found on your system</div>
            <div className="alert-detail">{adbCheck.path}</div>
          </div>
        </div>
      ) : (
        <div className="alert is-warning">
          <span className="codicon codicon-warning" />
          <div>
            <div className="alert-title">ADB not found</div>
            <div className="alert-detail">
              ADB is not available on your PATH. You can install it now or install it manually later.
            </div>
          </div>
        </div>
      )}

      {!adbCheck?.found && (
        <div>
          {installing ? (
            <div>
              <div className="progress-status" style={{ marginTop: '12px' }}>
                <span>{stageLabel}</span>
                {installProgress?.stage !== 'installing' && (
                  <span className="percent">{installProgress?.percent ?? 0}%</span>
                )}
              </div>
              {installProgress?.stage !== 'installing' && (
                <div className="progress-bar">
                  <div
                    className="progress-fill"
                    style={{ width: `${installProgress?.percent ?? 0}%` }}
                  />
                </div>
              )}
              {installProgress?.message && (
                <div className="adb-download-message">{installProgress.message}</div>
              )}
            </div>
          ) : (
            <div style={{ marginTop: '12px' }}>
              <button type="button" className="btn btn-primary" onClick={onInstall}>
                Install ADB{adbCheck?.installMethod ? ` with ${adbCheck.installMethod}` : ''}
              </button>
            </div>
          )}
          {error && (
            <div className="alert is-error">
              <span className="codicon codicon-error" />
              <div>
                <div className="alert-title">Installation failed</div>
                <div className="alert-detail">{error}</div>
              </div>
            </div>
          )}
        </div>
      )}

      {adbCheck?.found && (
        <p className="step-desc" style={{ marginTop: '12px' }}>
          No action needed — ADB is ready to use.
        </p>
      )}
    </div>
  );
}

function McpClientsStep({
  clients,
  selected,
  onToggle,
  loading,
}: {
  clients: McpClient[];
  selected: Set<string>;
  onToggle: (id: string) => void;
  loading: boolean;
}) {
  if (loading) return <p className="step-desc">Detecting installed AI tools...</p>;
  return (
    <div>
      <p className="step-desc">
        Select the <strong>AI tools and IDEs</strong> where Android UI MCP Server should be configured.
      </p>
      <div className="tile-grid">
        {clients.map((client) => (
          <label
            key={client.id}
            className={`tile ${selected.has(client.id) ? 'selected' : ''} ${
              !client.installed ? 'disabled' : ''
            }`}
          >
            <input
              type="checkbox"
              checked={selected.has(client.id)}
              onChange={() => onToggle(client.id)}
              disabled={!client.installed}
            />
            <span className="tile-body">
              <span className="tile-label">{client.display_name}</span>
            </span>
            {client.installed ? (
              <span className="tag tag-info">detected</span>
            ) : (
              <span className="tag">not installed</span>
            )}
          </label>
        ))}
      </div>
    </div>
  );
}

function PathStep({
  path,
  scope,
  elevated,
  onChange,
  onScopeChange,
  onBrowse,
}: {
  path: string;
  scope: InstallScope;
  elevated: boolean;
  onChange: (path: string) => void;
  onScopeChange: (scope: InstallScope) => void;
  onBrowse: () => void;
}) {
  return (
    <div>
      <p className="step-desc">Choose who can use this installation:</p>
      <div className="tile-grid">
        <label className={`tile ${scope === 'currentUser' ? 'selected' : ''}`}>
          <input
            type="radio"
            name="scope"
            checked={scope === 'currentUser'}
            onChange={() => onScopeChange('currentUser')}
          />
          <span className="tile-body">
            <span className="tile-label">Install for me only</span>
            <span className="tile-note">No administrator permission required</span>
          </span>
        </label>
        <label className={`tile ${scope === 'allUsers' ? 'selected' : ''}`}>
          <input
            type="radio"
            name="scope"
            checked={scope === 'allUsers'}
            onChange={() => onScopeChange('allUsers')}
          />
          <span className="tile-body">
            <span className="tile-label">Install for all users</span>
            <span className="tile-note">
              {elevated ? 'Administrator permission granted' : 'Requires administrator permission'}
            </span>
          </span>
        </label>
      </div>
      <p className="step-desc" style={{ marginTop: '14px' }}>
        Installation directory:
      </p>
      <div className="path-row">
        <input
          className="path-input"
          value={path}
          onChange={(event) => onChange(event.target.value)}
          spellCheck={false}
        />
        <button type="button" className="btn" onClick={onBrowse}>
          Browse...
        </button>
      </div>
      <p className="path-note">Approximately 430 MB of application files will be extracted.</p>
    </div>
  );
}

function ProgressStep({ progress, logLines, error }: { progress: ProgressEvent | null; logLines: string[]; error: string | null }) {
  const percent = progress?.percent ?? 0;
  const simpleBarRef = useRef<SimpleBarCore | null>(null);
  const autoScrollRef = useRef(true);

  // Auto-scroll to bottom when new log lines arrive (if user hasn't scrolled up).
  useEffect(() => {
    if (!autoScrollRef.current) return;
    const scrollElement = simpleBarRef.current?.getScrollElement?.();
    if (scrollElement) {
      scrollElement.scrollTop = scrollElement.scrollHeight;
    }
  }, [logLines]);

  const onScroll = () => {
    const scrollElement = simpleBarRef.current?.getScrollElement?.();
    if (!scrollElement) return;
    const isNearBottom = scrollElement.scrollHeight - scrollElement.scrollTop - scrollElement.clientHeight < 40;
    autoScrollRef.current = isNearBottom;
  };

  return (
    <div style={{ display: 'flex', flexDirection: 'column', flex: 1, minHeight: 0 }}>
      <div className="progress-status">
        <span>{progress?.phase ?? 'Starting...'}</span>
        <span className="percent">{percent}%</span>
      </div>
      <div className={`progress-bar ${error ? 'is-error' : ''}`}>
        <div className="progress-fill" style={{ width: `${percent}%` }} />
      </div>
      <div className="progress-log">
        <SimpleBar
          ref={simpleBarRef}
          style={{ height: '100%' }}
          autoHide={false}
          scrollableNodeProps={{ onScroll }}
        >
          {logLines.map((line, index) => (
            <div key={index} className={`progress-log-line ${line.startsWith('[ERROR]') ? 'error' : ''}`}>
              {line}
            </div>
          ))}
        </SimpleBar>
      </div>
      {error && (
        <div className="alert is-error">
          <span className="codicon codicon-error" />
          <div>
            <div className="alert-title">Installation failed</div>
            <div className="alert-detail">{error}</div>
          </div>
        </div>
      )}
    </div>
  );
}

function FinishStep({ launchOnFinish, onToggleLaunch }: { launchOnFinish: boolean; onToggleLaunch: (value: boolean) => void }) {
  return (
    <div className="finish-body">
      <span className="finish-icon"><span className="codicon codicon-pass-filled" /></span>
      <div className="finish-text">
        <strong>Android UI MCP Server</strong> has been installed successfully.
      </div>
      <label className="finish-checkbox">
        <input type="checkbox" checked={launchOnFinish} onChange={(event) => onToggleLaunch(event.target.checked)} />
        Launch Android UI MCP Server now
      </label>
    </div>
  );
}
