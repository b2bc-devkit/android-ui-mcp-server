/**
 * Root admin UI component.
 *
 * Orchestrates the overall layout, wires together all hooks
 * (`useSocket`, `useBootstrap`, `useWizard`, `useSessions`, `useConsole`,
 * `useConnectLookup`, `useTools`), and delegates rendering to dedicated
 * components in `./components/`.
 *
 * The component is intentionally thin — all UI sections are rendered by
 * single-purpose components, and all stateful logic lives in hooks.
 */

import { useEffect, useMemo, useRef, useState } from 'react';
import { ConfigProvider, Row, Col, Card, Spin } from 'antd';
import type { ThemeConfig } from 'antd';
import { useQuery } from '@tanstack/react-query';
import appLogo from '../../assets/icons/android-ui-mcp-server-64.png';

import {
  UI_STRINGS,
  LOCALE_OPTIONS,
  detectLocale,
  type Locale,
  type LocaleOption
} from './i18n/index.js';

import type {
  Snapshot,
  ThemeMode,
  AdbRuntime,
  AdbDownloadProgress
} from './types.js';
import { EMPTY_SNAPSHOT } from './types.js';
import { normalizeSnapshot } from './utils/sessionHelpers.js';
import { formatTemplate } from './utils/formatHelpers.js';
import { translateUiLogMessage, parseLogs } from './utils/logHelpers.js';
import {
  getPhaseDisplay,
  getSocketDisplay,
  getStatusLevelDisplay
} from './utils/phaseHelpers.js';

import { useSocket } from './hooks/useSocket.js';
import { useBootstrap } from './hooks/useBootstrap.js';
import { useWizard } from './hooks/useWizard.js';
import { useSessions } from './hooks/useSessions.js';
import { useConsole } from './hooks/useConsole.js';
import { useToolProgressScroll } from './hooks/useToolProgressScroll.js';
import { useErrorToast } from './hooks/useErrorToast.js';
import { useConnectLookup } from './hooks/useConnectLookup.js';
import { useTools } from './hooks/useTools.js';
import { useReadme } from './hooks/useReadme.js';

import { lazy, Suspense } from 'react';
import { Header } from './components/Header.js';
import { InfoSection } from './components/InfoSection.js';
import { SessionsList } from './components/SessionsList.js';

// Lazy-load below-the-fold / heavy components to reduce initial bundle size.
// MarkdownRenderer (react-markdown + remark-gfm) is pulled in by ToolsList and
// InfoSection, so keeping those lazy splits the markdown vendor chunk out of
// the initial load.
const Wizard = lazy(() => import('./components/Wizard.js').then((m) => ({ default: m.Wizard })));
const AgentsList = lazy(() => import('./components/AgentsList.js').then((m) => ({ default: m.AgentsList })));
const ToolProgress = lazy(() => import('./components/ToolProgress.js').then((m) => ({ default: m.ToolProgress })));
const ToolsList = lazy(() => import('./components/ToolsList.js').then((m) => ({ default: m.ToolsList })));
const Diagnostics = lazy(() => import('./components/Diagnostics.js').then((m) => ({ default: m.Diagnostics })));

// ─── Ant Design theme configs ──────────────────────────────────────────────

/** Light theme tokens for Ant Design. */
const LIGHT_THEME: ThemeConfig = {
  token: {
    colorPrimary: '#16a34a',
    colorBgBase: '#f1f5f9',
    colorTextBase: '#0f172a',
    colorTextSecondary: '#334155',
    borderRadius: 10,
    fontSize: 15
  },
  components: {
    Card: { colorBgContainer: '#ffffff' },
    Input: { colorBgContainer: '#ffffff' },
    Select: { colorBgContainer: '#ffffff' },
    Progress: { defaultColor: '#16a34a', remainingColor: '#cbd5e1' }
  }
};

/** Dark theme tokens for Ant Design. */
const DARK_THEME: ThemeConfig = {
  token: {
    colorPrimary: '#22c55e',
    colorBgBase: '#0b1220',
    colorTextBase: '#e5e7eb',
    colorTextSecondary: '#cbd5e1',
    borderRadius: 10,
    fontSize: 15
  },
  components: {
    Card: { colorBgContainer: '#111827' },
    Input: { colorBgContainer: '#0b1220' },
    Select: { colorBgContainer: '#0b1220' },
    Progress: { defaultColor: '#22c55e', remainingColor: '#1f2937' }
  }
};

// ─── App component ─────────────────────────────────────────────────────────

/**
 * Root admin UI component.
 *
 * @returns The full admin UI wrapped in an Ant Design `ConfigProvider`.
 */
export function App() {
  // ── Core snapshot state ────────────────────────────────────────────────
  const [snapshot, setSnapshot] = useState<Snapshot>(EMPTY_SNAPSHOT);
  const [qrImage, setQrImage] = useState('');
  const [serviceName, setServiceName] = useState('');
  const [adbRuntime, setAdbRuntime] = useState<AdbRuntime | null>(null);
  const [adbDownloading, setAdbDownloading] = useState(false);
  const [shuttingDown, setShuttingDown] = useState(false);
  const [nowMs, setNowMs] = useState(() => Date.now());

  // ── UI state ───────────────────────────────────────────────────────────
  const [activeLocale, setActiveLocale] = useState('pl');
  const [themeMode, setThemeMode] = useState<ThemeMode>('dark');
  const [isTopMetaPinned, setIsTopMetaPinned] = useState(true);
  const [isTopMetaSticky, setIsTopMetaSticky] = useState(false);
  const [isDiagnosticsPinned, setIsDiagnosticsPinned] = useState(true);

  // ── i18n ───────────────────────────────────────────────────────────────
  const localeOptions: readonly LocaleOption[] = LOCALE_OPTIONS;

  const detectTheme = (): ThemeMode => {
    if (window.matchMedia && window.matchMedia('(prefers-color-scheme: dark)').matches) {
      return 'dark';
    }
    return 'light';
  };

  const t = (key: string): string => {
    const bundle = UI_STRINGS[activeLocale as Locale] || UI_STRINGS.en;
    return (bundle as Record<string, string>)[key] || (UI_STRINGS.en as Record<string, string>)[key] || key;
  };

  // ── Derived state ──────────────────────────────────────────────────────
  const isFinished = snapshot.phase === 'finished' || snapshot.phase === 'completed';
  const hasTrackedSessions = snapshot.activeSessions.length > 0;
  const showServerControls = hasTrackedSessions || (isFinished && (
    snapshot.transport === 'wifi' || snapshot.transport === 'usb'
  ));

  // ── Error toast system ─────────────────────────────────────────────────
  const { showError } = useErrorToast();

  // ── Socket ─────────────────────────────────────────────────────────────
  const {
    socketState,
    setSocketState,
    socketRef,
    transportRef
  } = useSocket(
    (next) => setSnapshot(next),
    (line) => setSnapshot((prev) => ({
      ...prev,
      logs: [...prev.logs, line].slice(-1000)
    })),
    (msg) => {
      showError(`${t('socketError')}: ${msg}`, msg, { t });
    }
  );

  // ── ADB runtime updates via socket ─────────────────────────────────────
  useEffect(() => {
    const socket = socketRef.current;
    if (!socket) return;

    const onAdbRuntimeUpdate = (info: AdbRuntime) => {
      setAdbRuntime(info);
      setAdbDownloading(false);
    };

    const onAdbDownloadProgress = (info: AdbDownloadProgress) => {
      if (info.stage === 'done' || info.stage === 'error') {
        setAdbDownloading(false);
      } else {
        setAdbDownloading(true);
      }
    };

    socket.on('adb-runtime-update', onAdbRuntimeUpdate);
    socket.on('adb-download-progress', onAdbDownloadProgress);

    return () => {
      socket.off('adb-runtime-update', onAdbRuntimeUpdate);
      socket.off('adb-download-progress', onAdbDownloadProgress);
    };
  }, [socketRef]);

  // ── Shutdown state tracking ────────────────────────────────────────────
  useEffect(() => {
    setShuttingDown(sessions.sessionActionInFlight === 'shutdown');
  }, [sessions.sessionActionInFlight]);

  // ── Bootstrap ──────────────────────────────────────────────────────────
  const { data: bootstrapData, error: bootstrapError, refetch: refetchBootstrap } = useBootstrap();

  useEffect(() => {
    if (!bootstrapData) return;
    setQrImage(bootstrapData.qrImageDataUrl);
    setServiceName(bootstrapData.serviceName);
    setAdbRuntime(bootstrapData.adb || null);
    setSnapshot(normalizeSnapshot(bootstrapData.diagnostics));
  }, [bootstrapData]);

  // Re-fetch bootstrap when entering QR discovery phase (new QR code)
  const prevQrPhaseRef = useRef(false);
  useEffect(() => {
    const inQrPhase = snapshot.phase === 'discovering-pairing-endpoint' && snapshot.pairingMethod === 'qr';
    if (!inQrPhase) {
      prevQrPhaseRef.current = false;
      return;
    }
    if (prevQrPhaseRef.current) return;
    prevQrPhaseRef.current = true;

    void (async () => {
      try {
        const response = await fetch('/bootstrap', { cache: 'no-store' });
        if (!response.ok) return;
        const data = (await response.json()) as { qrImageDataUrl?: string; serviceName?: string };
        if (data.qrImageDataUrl) setQrImage(data.qrImageDataUrl);
        if (data.serviceName) setServiceName(data.serviceName);
      } catch {
        // best-effort refresh — ignore errors
      }
    })();
  }, [snapshot.phase, snapshot.pairingMethod]);

  useEffect(() => {
    if (!bootstrapError) return;
    const message = bootstrapError instanceof Error ? bootstrapError.message : String(bootstrapError);
    showError(`${t('bootstrapError')}: ${message}`, bootstrapError, { t });
  }, [bootstrapError, showError, t]);

  // ── Polling (HTTP fallback for snapshot) ───────────────────────────────
  const { data: pingSnapshot } = useQuery({
    queryKey: ['startup-status-ping'],
    queryFn: async () => {
      const response = await fetch('/status', { cache: 'no-store' });
      if (!response.ok) {
        throw new Error(`HTTP ${response.status}`);
      }
      return (await response.json()) as Snapshot;
    },
    refetchInterval: 2000,
    refetchIntervalInBackground: true,
    retry: 1
  });

  useEffect(() => {
    if (!pingSnapshot) return;
    setSnapshot((prev) => {
      const mergedLogs = Array.isArray(pingSnapshot.logs) ? pingSnapshot.logs : prev.logs;
      // When socket is connected, trust socket.io for live tool activity state.
      const preserveRealtimeState = socketState === 'connected';
      return normalizeSnapshot({
        ...prev,
        ...pingSnapshot,
        ...(preserveRealtimeState ? {
          activeTools: prev.activeTools,
          aiAgents: prev.aiAgents,
          toolProgress: prev.toolProgress
        } : {}),
        logs: mergedLogs.slice(-1000)
      });
    });
  }, [pingSnapshot, socketState]);

  // ── Tick for countdown timers ──────────────────────────────────────────
  useEffect(() => {
    const interval = setInterval(() => setNowMs(Date.now()), 250);
    return () => clearInterval(interval);
  }, []);

  // ── Transport ref sync ─────────────────────────────────────────────────
  useEffect(() => {
    transportRef.current = snapshot.transport;
  }, [snapshot.transport]);

  // ── Wizard hook ────────────────────────────────────────────────────────
  const wizard = useWizard(snapshot, t, setSnapshot, showError);
  const { manualStatus, setManualStatus } = wizard;

  // ── Sessions hook ──────────────────────────────────────────────────────
  const sessions = useSessions(snapshot, t, setSnapshot, setManualStatus, showError);

  // ── Tools hook ─────────────────────────────────────────────────────────
  const tools = useTools(snapshot, activeLocale);

  // ── README hook (project documentation for the Information section) ────
  const readme = useReadme();

  // ── Parsed logs ────────────────────────────────────────────────────────
  const parsedLogs = useMemo(
    () => parseLogs(snapshot.logs, activeLocale, t, formatTemplate),
    [snapshot.logs, activeLocale, t]
  );

  // ── Console hook ───────────────────────────────────────────────────────
  const {
    autoScrollEnabled,
    setAutoScrollEnabled,
    consoleSimpleBarRef,
    onConsoleScroll,
    scrollConsoleToBottom
  } = useConsole(parsedLogs);

  const {
    autoScrollEnabled: toolProgressAutoScroll,
    setAutoScrollEnabled: setToolProgressAutoScroll,
    toolProgressSimpleBarRef,
    onToolProgressScroll,
    scrollToolProgressToBottom
  } = useToolProgressScroll(snapshot.toolProgress);

  // ── Clear log handler ──────────────────────────────────────────────────
  const onClearLog = async () => {
    try {
      await fetch('/control/log/clear', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: '{}'
      });
    } catch {
      // best-effort
    }
    setSnapshot((prev) => ({ ...prev, logs: [] }));
  };

  // ── Copy log handler ───────────────────────────────────────────────────
  const onCopyLog = () => {
    const text = snapshot.logs.join('\n');
    void navigator.clipboard?.writeText(text);
  };

  // ── Derived display values ─────────────────────────────────────────────
  const antdTheme = useMemo(() => (themeMode === 'light' ? LIGHT_THEME : DARK_THEME), [themeMode]);

  const elapsedSec = Math.max(0, Math.round(snapshot.elapsedMs / 1000));

  const localizedStatusMessage = useMemo(
    () => translateUiLogMessage(snapshot.statusMessage, t, formatTemplate),
    [snapshot.statusMessage, activeLocale, t]
  );

  const progressRatio = useMemo(() => {
    if (snapshot.transport === 'usb') {
      return snapshot.phase === 'completed' || snapshot.phase === 'finished' ? 100 : 50;
    }
    if (snapshot.transport !== 'wifi') return 0;
    if (!snapshot.pairingMethod) return 30;
    if (snapshot.phase === 'waiting-connect-endpoint') return 75;
    if (snapshot.phase === 'completed' || snapshot.phase === 'finished') return 100;
    if (snapshot.phase === 'pairing' || snapshot.phase === 'discovering-connect-endpoint') return 60;
    return 45;
  }, [snapshot.transport, snapshot.pairingMethod, snapshot.phase]);

  const currentStepIndex = Math.max(1, Math.round((progressRatio / 100) * 4));

  const adbVersionShort = useMemo(() => {
    const full = adbRuntime?.version || '';
    const versionMatch = full.match(/(\d+\.\d+\.\d+)/);
    return versionMatch ? versionMatch[1] : full;
  }, [adbRuntime?.version]);

  const adbWidgetTitle = adbRuntime?.installed
    ? `${t('adbVersion')}: ${adbRuntime?.version || t('statusOk')}`
    : `${t('adbVersion')}: ${adbRuntime?.message || t('adbMissing')}`;

  const adbWidgetText = adbRuntime?.installed
    ? `${t('adbVersion')}: ${adbRuntime?.version || (adbVersionShort ? `${t('adbProtocolVersion')}: ${adbVersionShort}` : t('statusOk'))}`
    : `${t('adbVersion')}: ${adbRuntime?.message || t('adbMissing')}`;

  const usbAttemptNumber = useMemo(() => {
    const fromStatus = snapshot.statusMessage.match(/(?:Próba USB|USB attempt) #(\d+)/i);
    if (fromStatus) return Number(fromStatus[1]);
    for (let i = snapshot.logs.length - 1; i >= 0; i -= 1) {
      const match = snapshot.logs[i].match(/(?:Próba USB|USB retry|USB attempt) #(\d+)/i);
      if (match) return Number(match[1]);
    }
    return 0;
  }, [snapshot.statusMessage, snapshot.logs]);

  const usbRetryBadgeText = formatTemplate(t('usbRetryBadge'), { attempt: usbAttemptNumber || 1 });

  // ── Connect lookup state ───────────────────────────────────────────────
  const hasSuggestedConnectAddress = Boolean(snapshot.suggestedConnectAddress?.trim());
  const isConnectDiscoveryStep = snapshot.transport === 'wifi'
    && Boolean(snapshot.pairingMethod)
    && (
      snapshot.phase === 'discovering-connect-endpoint'
      || snapshot.phase === 'waiting-connect-endpoint'
      || snapshot.phase === 'waiting-manual-fallback'
    );

  const connectEndpointAutoDiscoveryFailed = isConnectDiscoveryStep
    && !hasSuggestedConnectAddress
    && snapshot.showConnectStep;

  const showConnectDiscoveryLoading = isConnectDiscoveryStep
    && !hasSuggestedConnectAddress
    && !connectEndpointAutoDiscoveryFailed
    && (
      snapshot.phase === 'discovering-connect-endpoint'
      || snapshot.phase === 'waiting-connect-endpoint'
    );

  const { connectLookupInfoVisible, connectLookupInfoFadingOut } = useConnectLookup(showConnectDiscoveryLoading);
  const showConnectDiscoveryWarning = connectEndpointAutoDiscoveryFailed && !connectLookupInfoVisible;

  const showConnectStep = snapshot.transport === 'wifi'
    && Boolean(snapshot.pairingMethod)
    && snapshot.showConnectStep;

  const wizardLocked = snapshot.activeSessions.some((session) => session.online !== false);
  const pairingMethodSelectionDisabled = wizardLocked
    || snapshot.transport !== 'wifi'
    || !(
      snapshot.phase === 'waiting-pairing-method'
      || (snapshot.phase === 'discovering-pairing-endpoint' && snapshot.pairingMethod === 'qr')
    );

  // ── Display strings ────────────────────────────────────────────────────
  const socketDisplay = getSocketDisplay(socketState, snapshot.transport, t);
  const statusLevelDisplay = getStatusLevelDisplay(snapshot.statusLevel, t);
  const phaseDisplay = getPhaseDisplay(snapshot.phase, t);

  // ── Init locale & theme on mount ───────────────────────────────────────
  useEffect(() => {
    setActiveLocale(detectLocale());
    setThemeMode(detectTheme());
  }, []);

  useEffect(() => {
    document.documentElement.setAttribute('data-theme', themeMode);
    document.documentElement.style.colorScheme = themeMode;
  }, [themeMode]);

  // ── Sticky header height ───────────────────────────────────────────────
  useEffect(() => {
    const root = document.documentElement;
    const topMetaElement = document.querySelector('.top-meta-card') as HTMLElement | null;

    const updateStickyHeight = () => {
      if (!topMetaElement) {
        root.style.setProperty('--top-meta-sticky-height', '0px');
        return;
      }
      const height = Math.ceil(topMetaElement.getBoundingClientRect().height);
      root.style.setProperty('--top-meta-sticky-height', `${isTopMetaPinned ? height : 0}px`);
    };

    updateStickyHeight();
    window.addEventListener('resize', updateStickyHeight);

    let resizeObserver: ResizeObserver | null = null;
    if (typeof ResizeObserver !== 'undefined' && topMetaElement) {
      resizeObserver = new ResizeObserver(updateStickyHeight);
      resizeObserver.observe(topMetaElement);
    }

    return () => {
      window.removeEventListener('resize', updateStickyHeight);
      resizeObserver?.disconnect();
    };
  }, [activeLocale, themeMode, showServerControls, isTopMetaPinned]);

  // ── Sticky header scroll state ─────────────────────────────────────────
  useEffect(() => {
    if (!isTopMetaPinned) {
      setIsTopMetaSticky(false);
      return;
    }

    const updateStickyState = () => {
      const topMetaElement = document.querySelector('.top-meta-card') as HTMLElement | null;
      if (!topMetaElement || window.matchMedia('(max-width: 640px)').matches) {
        setIsTopMetaSticky(false);
        return;
      }
      const top = topMetaElement.getBoundingClientRect().top;
      setIsTopMetaSticky(window.scrollY > 0 && top <= 0);
    };

    updateStickyState();
    window.addEventListener('scroll', updateStickyState, { passive: true });
    window.addEventListener('resize', updateStickyState);

    return () => {
      window.removeEventListener('scroll', updateStickyState);
      window.removeEventListener('resize', updateStickyState);
    };
  }, [isTopMetaPinned]);

  // ── Document title ─────────────────────────────────────────────────────
  useEffect(() => {
    document.title = t('title');
  }, [activeLocale]);

  // ─── Render ────────────────────────────────────────────────────────────

  return (
    <ConfigProvider theme={antdTheme}>
      <div className="page">
        <Card className="main-card" variant="borderless">
          <Header
            t={t}
            activeLocale={activeLocale}
            setActiveLocale={setActiveLocale}
            themeMode={themeMode}
            setThemeMode={setThemeMode}
            isTopMetaPinned={isTopMetaPinned}
            setIsTopMetaPinned={setIsTopMetaPinned}
            isTopMetaSticky={isTopMetaSticky}
            localeOptions={localeOptions}
            adbRuntime={adbRuntime}
            adbWidgetTitle={adbWidgetTitle}
            adbWidgetText={adbWidgetText}
            showServerControls={showServerControls}
            onStopServer={sessions.onStopServer}
            onRestartServer={sessions.onRestartServer}
            adbDownloading={adbDownloading}
            onDownloadAdb={sessions.onDownloadAdb}
            shuttingDown={shuttingDown}
            onShutdownServer={sessions.onShutdownServer}
            appLogo={appLogo}
          />

          <Row gutter={[0, 0]}>
            <Col xs={24} lg={14} className="main-layout-col main-layout-col-left">
              <InfoSection
                t={t}
                manualStatus={manualStatus}
                setupCompletedBannerVisible={wizard.setupCompletedBannerVisible}
                isFinished={isFinished}
                wizardLocked={wizardLocked}
                hasTrackedSessions={hasTrackedSessions}
                phase={snapshot.phase}
                localizedStatusMessage={localizedStatusMessage}
                readme={readme}
              />

              <SessionsList
                t={t}
                activeSessions={snapshot.activeSessions}
                sessionActionInFlight={sessions.sessionActionInFlight}
                onDisconnectSession={sessions.onDisconnectSession}
                onReconnectSession={sessions.onReconnectSession}
                onKillSession={sessions.onKillSession}
                quickConnectIp={sessions.quickConnectIp}
                setQuickConnectIp={sessions.setQuickConnectIp}
                quickConnectPort={sessions.quickConnectPort}
                setQuickConnectPort={sessions.setQuickConnectPort}
                onQuickReconnectEndpoint={sessions.onQuickReconnectEndpoint}
              />

              <Suspense fallback={<div className="lazy-fallback"><Spin size="large" /></div>}>
              <Wizard
                t={t}
                snapshot={snapshot}
                currentStepIndex={currentStepIndex}
                progressRatio={progressRatio}
                qrImage={qrImage}
                serviceName={serviceName}
                pairingIp={wizard.pairingIp}
                setPairingIp={wizard.setPairingIp}
                pairingPort={wizard.pairingPort}
                setPairingPort={wizard.setPairingPort}
                pairingCode={wizard.pairingCode}
                setPairingCode={wizard.setPairingCode}
                connectIp={wizard.connectIp}
                setConnectIp={wizard.setConnectIp}
                connectPort={wizard.connectPort}
                setConnectPort={wizard.setConnectPort}
                onSelectTransport={wizard.onSelectTransport}
                onSelectPairingMethod={wizard.onSelectPairingMethod}
                onSubmitManualPair={wizard.onSubmitManualPair}
                onSubmitConnect={wizard.onSubmitConnect}
                onSubmitUsbConnect={wizard.onSubmitUsbConnect}
                wizardLocked={wizardLocked}
                pairingMethodSelectionDisabled={pairingMethodSelectionDisabled}
                showConnectStep={showConnectStep}
                hasSuggestedConnectAddress={hasSuggestedConnectAddress}
                isConnectDiscoveryStep={isConnectDiscoveryStep}
                showConnectDiscoveryLoading={showConnectDiscoveryLoading}
                showConnectDiscoveryWarning={showConnectDiscoveryWarning}
                connectLookupInfoVisible={connectLookupInfoVisible}
                connectLookupInfoFadingOut={connectLookupInfoFadingOut}
                usbRetryBadgeText={usbRetryBadgeText}
                usbAttemptNumber={usbAttemptNumber}
              />
              </Suspense>

              <Suspense fallback={<div className="lazy-fallback"><Spin size="large" /></div>}>
              <AgentsList
                t={t}
                aiAgents={snapshot.aiAgents}
              />
              </Suspense>

              <Suspense fallback={<div className="lazy-fallback"><Spin size="large" /></div>}>
              <ToolProgress
                t={t}
                toolProgress={snapshot.toolProgress}
                nowMs={nowMs}
                expandedCollapsedToolKeys={tools.expandedCollapsedToolKeys}
                setExpandedCollapsedToolKeys={tools.setExpandedCollapsedToolKeys}
                autoScrollEnabled={toolProgressAutoScroll}
                setAutoScrollEnabled={setToolProgressAutoScroll}
                toolProgressSimpleBarRef={toolProgressSimpleBarRef}
                onToolProgressScroll={onToolProgressScroll}
                scrollToolProgressToBottom={scrollToolProgressToBottom}
              />
              </Suspense>

              <Suspense fallback={<div className="lazy-fallback"><Spin size="large" /></div>}>
              <ToolsList
                t={t}
                activeTools={snapshot.activeTools}
                expandedToolKeys={tools.expandedToolKeys}
                setExpandedToolKeys={tools.setExpandedToolKeys}
                toolMdCache={tools.toolMdCache}
              />
              </Suspense>
            </Col>

            <Col xs={24} lg={10} className="main-layout-col main-layout-col-right">
              <Suspense fallback={<div className="lazy-fallback"><Spin size="large" /></div>}>
              <Diagnostics
                t={t}
                isDiagnosticsPinned={isDiagnosticsPinned}
                setIsDiagnosticsPinned={setIsDiagnosticsPinned}
                socketDisplay={socketDisplay}
                socketState={socketState}
                statusLevelDisplay={statusLevelDisplay}
                statusLevel={snapshot.statusLevel}
                phaseDisplay={phaseDisplay}
                phase={snapshot.phase}
                elapsedSec={elapsedSec}
                timeoutMs={snapshot.timeoutMs}
                nowMs={nowMs}
                localizedStatusMessage={localizedStatusMessage}
                parsedLogs={parsedLogs}
                autoScrollEnabled={autoScrollEnabled}
                setAutoScrollEnabled={setAutoScrollEnabled}
                consoleSimpleBarRef={consoleSimpleBarRef}
                onConsoleScroll={onConsoleScroll}
                scrollConsoleToBottom={scrollConsoleToBottom}
                onClearLog={onClearLog}
                onCopyLog={onCopyLog}
                isFinished={isFinished}
                wizardLocked={wizardLocked}
                hasTrackedSessions={hasTrackedSessions}
              />
              </Suspense>
            </Col>
          </Row>
        </Card>
      </div>
    </ConfigProvider>
  );
}
