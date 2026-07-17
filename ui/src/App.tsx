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

import { PoweroffOutlined } from '@ant-design/icons';
import { useQuery } from '@tanstack/react-query';
import type { ThemeConfig } from 'antd';
import { Card, Checkbox, Col, ConfigProvider, Row, Typography } from 'antd';
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import appLogo from '../../assets/icons/android-ui-mcp-server-64.png';
import { AboutSection } from './components/AboutSection.js';
import { AgentsList } from './components/AgentsList.js';
import { Diagnostics } from './components/Diagnostics.js';
import { EmulatorsSection } from './components/EmulatorsSection.js';
import { ErrorBoundary } from './components/ErrorBoundary.js';
import { Header } from './components/Header.js';
import { buildLivePreviewDevices, LivePreviewSection } from './components/LivePreviewSection.js';
import { SessionsList } from './components/SessionsList.js';
import { SetupSection } from './components/SetupSection.js';
import { ToolProgress } from './components/ToolProgress.js';
import { ToolsList } from './components/ToolsList.js';
import { WifiQuickConnectSection } from './components/WifiQuickConnectSection.js';
import { Wizard } from './components/Wizard.js';
import { useBootstrap } from './hooks/useBootstrap.js';
import { useConnectLookup } from './hooks/useConnectLookup.js';
import { useConsole } from './hooks/useConsole.js';
import { useConsoleCapture } from './hooks/useConsoleCapture.js';
import { useEmulators } from './hooks/useEmulators.js';
import { useErrorToast } from './hooks/useErrorToast.js';
import { useReadme } from './hooks/useReadme.js';
import { useSessions } from './hooks/useSessions.js';
import { useSocket } from './hooks/useSocket.js';
import { useToolProgressScroll } from './hooks/useToolProgressScroll.js';
import { useTools } from './hooks/useTools.js';
import { useWizard } from './hooks/useWizard.js';
import {
  detectLocale,
  LOCALE_OPTIONS,
  type Locale,
  type LocaleOption,
  UI_STRINGS,
} from './i18n/index.js';
import type { AdbDownloadProgress, AdbRuntime, Snapshot, ThemeMode } from './types.js';
import { EMPTY_SNAPSHOT } from './types.js';
import { formatTemplate } from './utils/formatHelpers.js';
import { parseLogs, translateUiLogMessage } from './utils/logHelpers.js';
import { getPhaseDisplay, getSocketDisplay, getStatusLevelDisplay } from './utils/phaseHelpers.js';
import { normalizeSnapshot } from './utils/sessionHelpers.js';

const ADB_VERSION_RE = /(\d+\.\d+\.\d+)/;
const USB_ATTEMPT_STATUS_RE = /(?:Próba USB|USB attempt) #(\d+)/i;
const USB_ATTEMPT_LOG_RE = /(?:Próba USB|USB retry|USB attempt) #(\d+)/i;

// ─── Ant Design theme configs ──────────────────────────────────────────────

/** Light theme tokens for Ant Design. */
const LIGHT_THEME: ThemeConfig = {
  token: {
    colorPrimary: '#16a34a',
    colorBgBase: '#f1f5f9',
    colorTextBase: '#0f172a',
    colorTextSecondary: '#334155',
    borderRadius: 10,
    fontSize: 15,
  },
  components: {
    Card: { colorBgContainer: '#ffffff' },
    Input: { colorBgContainer: '#ffffff' },
    Select: { colorBgContainer: '#ffffff' },
    Progress: { defaultColor: '#16a34a', remainingColor: '#cbd5e1' },
  },
};

/** Dark theme tokens for Ant Design. */
const DARK_THEME: ThemeConfig = {
  token: {
    colorPrimary: '#22c55e',
    colorBgBase: '#0b1220',
    colorTextBase: '#e5e7eb',
    colorTextSecondary: '#cbd5e1',
    borderRadius: 10,
    fontSize: 15,
  },
  components: {
    Card: { colorBgContainer: '#111827' },
    Input: { colorBgContainer: '#0b1220' },
    Select: { colorBgContainer: '#0b1220' },
    Progress: { defaultColor: '#22c55e', remainingColor: '#1f2937' },
  },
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
  const [nowMs, setNowMs] = useState(() => Date.now());

  // ── UI state ───────────────────────────────────────────────────────────
  const [activeLocale, setActiveLocale] = useState('pl');
  const [themeMode, setThemeMode] = useState<ThemeMode>('dark');
  const [isTopMetaPinned, setIsTopMetaPinned] = useState(true);
  const [isTopMetaSticky, setIsTopMetaSticky] = useState(false);
  const [isDiagnosticsPinned, setIsDiagnosticsPinned] = useState(false);

  // ── Live Preview (scrcpy) ──────────────────────────────────────────────
  const [selectedLivePreviewSerial, setSelectedLivePreviewSerial] = useState<string | null>(null);

  // ── Server shutdown state ──────────────────────────────────────────────
  const [serverShuttingDown, setServerShuttingDown] = useState(false);
  const [autoCloseOnShutdown, setAutoCloseOnShutdown] = useState(true);

  // ── Frontend console log buffer ────────────────────────────────────────
  // Frontend log lines (captured by useConsoleCapture) are stored separately
  // so they can be re-merged into the snapshot whenever the server pushes a
  // new diagnostic-snapshot (which only contains server-side logs and would
  // otherwise overwrite/erase the frontend logs).
  const frontendLogsRef = useRef<string[]>([]);

  // Auto-close the window when the server shuts down (if the user opted in).
  // In Electron, `window.close()` closes the BrowserWindow. In a browser,
  // `window.close()` works for tabs/windows opened via script; otherwise it's
  // a no-op (the browser will show its default "you can close this tab" UI).
  useEffect(() => {
    if (!serverShuttingDown || !autoCloseOnShutdown) return;
    const timer = setTimeout(() => {
      try {
        window.close();
      } catch {
        /* no-op */
      }
    }, 1500);
    return () => clearTimeout(timer);
  }, [serverShuttingDown, autoCloseOnShutdown]);

  // ── Section collapse state ─────────────────────────────────────────────
  const [collapsedSections, setCollapsedSections] = useState<Record<string, boolean>>({
    about: true,
    setup: true,
  });
  const [manuallyToggled, setManuallyToggled] = useState<Record<string, boolean>>({});

  const toggleSection = useCallback((key: string) => {
    setCollapsedSections((prev) => ({ ...prev, [key]: !prev[key] }));
    setManuallyToggled((prev) => ({ ...prev, [key]: true }));
  }, []);

  const onToggleAbout = useCallback(() => toggleSection('about'), [toggleSection]);
  const onToggleSetup = useCallback(() => toggleSection('setup'), [toggleSection]);
  const onToggleSessions = useCallback(() => toggleSection('sessions'), [toggleSection]);
  const onToggleWizard = useCallback(() => toggleSection('wizard'), [toggleSection]);
  const onToggleAgents = useCallback(() => toggleSection('agents'), [toggleSection]);
  const onToggleToolProgress = useCallback(() => toggleSection('toolProgress'), [toggleSection]);
  const onToggleTools = useCallback(() => toggleSection('tools'), [toggleSection]);
  const onToggleDiagnostics = useCallback(() => toggleSection('diagnostics'), [toggleSection]);
  const onToggleLivePreview = useCallback(() => toggleSection('livePreview'), [toggleSection]);
  const onToggleEmulators = useCallback(() => toggleSection('emulators'), [toggleSection]);
  const onToggleWifiQuickConnect = useCallback(
    () => toggleSection('wifiQuickConnect'),
    [toggleSection],
  );

  // Auto-collapse the agents section when empty and auto-expand when agents appear.
  const prevAgentCountRef = useRef<number | null>(null);
  useEffect(() => {
    if (manuallyToggled.agents) return;
    const currentCount = snapshot.aiAgents.length;
    const prevCount = prevAgentCountRef.current;
    if (prevCount === null) {
      setCollapsedSections((prev) => ({ ...prev, agents: currentCount === 0 }));
    } else if (currentCount > 0 && prevCount === 0) {
      setCollapsedSections((prev) => ({ ...prev, agents: false }));
    }
    prevAgentCountRef.current = currentCount;
  }, [snapshot.aiAgents.length, manuallyToggled.agents]);

  // Auto-collapse the tools section when no tool is in use and auto-expand when any tool is in use.
  const prevToolsInUseRef = useRef<boolean | null>(null);
  useEffect(() => {
    if (manuallyToggled.tools) return;
    const anyToolInUse = snapshot.activeTools.some((tool) => tool.inUse);
    const prevInUse = prevToolsInUseRef.current;
    if (prevInUse === null) {
      setCollapsedSections((prev) => ({ ...prev, tools: !anyToolInUse }));
    } else if (anyToolInUse && !prevInUse) {
      setCollapsedSections((prev) => ({ ...prev, tools: false }));
    }
    prevToolsInUseRef.current = anyToolInUse;
  }, [snapshot.activeTools, manuallyToggled.tools]);

  // ── i18n ───────────────────────────────────────────────────────────────
  const localeOptions: readonly LocaleOption[] = LOCALE_OPTIONS;

  const detectTheme = (): ThemeMode => {
    if (window.matchMedia?.('(prefers-color-scheme: dark)').matches) {
      return 'dark';
    }
    return 'light';
  };

  const t = useCallback(
    (key: string): string => {
      const bundle = UI_STRINGS[activeLocale as Locale] || UI_STRINGS.en;
      return (
        (bundle as Record<string, string>)[key] ||
        (UI_STRINGS.en as Record<string, string>)[key] ||
        key
      );
    },
    [activeLocale],
  );

  // ── Derived state ──────────────────────────────────────────────────────
  const isFinished = useMemo(
    () => snapshot.phase === 'finished' || snapshot.phase === 'completed',
    [snapshot.phase],
  );
  const hasTrackedSessions = useMemo(
    () => snapshot.activeSessions.length > 0,
    [snapshot.activeSessions],
  );
  // Whether at least one active WiFi session exists — the quick WiFi reconnect
  // section is only shown when a device has been paired via WiFi before.
  const hasWifiSession = useMemo(
    () => snapshot.activeSessions.some((s) => s.transport === 'wifi'),
    [snapshot.activeSessions],
  );
  const livePreviewDevices = useMemo(
    () => buildLivePreviewDevices(snapshot.activeSessions),
    [snapshot.activeSessions],
  );
  const showServerControls = useMemo(
    () =>
      hasTrackedSessions ||
      (isFinished && (snapshot.transport === 'wifi' || snapshot.transport === 'usb')),
    [hasTrackedSessions, isFinished, snapshot.transport],
  );

  // ── Error toast system ─────────────────────────────────────────────────
  const { showError, showSuccess, showInfo } = useErrorToast();

  // ── Socket ─────────────────────────────────────────────────────────────
  const { socketState, socketRef, transportRef } = useSocket(
    (next) =>
      setSnapshot({
        ...next,
        logs: [...(next.logs || []), ...frontendLogsRef.current].slice(-1000),
      }),
    (line) =>
      setSnapshot((prev) => ({
        ...prev,
        logs: [...prev.logs, line].slice(-1000),
      })),
    (msg) => {
      showError(`${t('socketError')}: ${msg}`, msg, { t });
    },
  );

  // ── Emulators (Socket.IO pub/sub) ─────────────────────────────────────
  const emulators = useEmulators(socketRef);

  // ── Browser console capture ───────────────────────────────────────────
  // Intercept console.log/error/warn/info/debug and forward each call to the
  // Diagnostics panel so frontend errors are visible alongside backend logs.
  // Lines are also stored in frontendLogsRef so they survive snapshot
  // replacements from the server (which only contains server-side logs).
  useConsoleCapture({
    onLog: (line) => {
      frontendLogsRef.current = [...frontendLogsRef.current, line].slice(-500);
      setSnapshot((prev) => ({
        ...prev,
        logs: [...prev.logs, line].slice(-1000),
      }));
    },
  });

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

  // ── Bootstrap ──────────────────────────────────────────────────────────
  const { data: bootstrapData, error: bootstrapError } = useBootstrap();

  useEffect(() => {
    if (!bootstrapData) return;
    setQrImage(bootstrapData.qrImageDataUrl);
    setServiceName(bootstrapData.serviceName);
    setAdbRuntime(bootstrapData.adb || null);
    const bootSnap = normalizeSnapshot(bootstrapData.diagnostics);
    setSnapshot({
      ...bootSnap,
      logs: [...(bootSnap.logs || []), ...frontendLogsRef.current].slice(-1000),
    });
  }, [bootstrapData]);

  // Re-fetch bootstrap when entering QR discovery phase (new QR code)
  const prevQrPhaseRef = useRef(false);
  useEffect(() => {
    const inQrPhase =
      snapshot.phase === 'discovering-pairing-endpoint' && snapshot.pairingMethod === 'qr';
    if (!inQrPhase) {
      prevQrPhaseRef.current = false;
      return;
    }
    if (prevQrPhaseRef.current) return;
    prevQrPhaseRef.current = true;

    const abortController = new AbortController();
    void (async () => {
      try {
        const response = await fetch('/bootstrap', {
          cache: 'no-store',
          signal: abortController.signal,
        });
        if (!response.ok) return;
        const data = (await response.json()) as { qrImageDataUrl?: string; serviceName?: string };
        if (data.qrImageDataUrl) setQrImage(data.qrImageDataUrl);
        if (data.serviceName) setServiceName(data.serviceName);
      } catch {
        // best-effort refresh — ignore errors (including AbortError)
      }
    })();
    return () => abortController.abort();
  }, [snapshot.phase, snapshot.pairingMethod]);

  useEffect(() => {
    if (!bootstrapError) return;
    const message =
      bootstrapError instanceof Error ? bootstrapError.message : String(bootstrapError);
    showError(`${t('bootstrapError')}: ${message}`, bootstrapError, { t });
  }, [bootstrapError, showError, t]);

  // ── Polling (HTTP fallback for snapshot) ───────────────────────────────
  // The backend broadcasts `diagnostic-snapshot` via Socket.IO every 2s
  // (snapshot_broadcaster in diagnostics.rs). When the socket is connected,
  // HTTP polling is redundant — both hit build_snapshot() at the same cadence.
  // Polling is only enabled as a fallback when the socket is not connected
  // (connecting / error / inactive), so the UI still updates during reconnects.
  const { data: pingSnapshot } = useQuery({
    queryKey: ['startup-status-ping'],
    queryFn: async () => {
      const response = await fetch('/status', { cache: 'no-store' });
      if (!response.ok) {
        throw new Error(`HTTP ${response.status}`);
      }
      return (await response.json()) as Snapshot;
    },
    refetchInterval: socketState === 'connected' ? false : 2000,
    refetchIntervalInBackground: true,
    retry: 1,
  });

  useEffect(() => {
    if (!pingSnapshot) return;
    setSnapshot((prev) => {
      const serverLogs = Array.isArray(pingSnapshot.logs) ? pingSnapshot.logs : prev.logs;
      // Merge server logs with frontend-only logs so console captures survive
      // snapshot replacements from the server.
      const mergedLogs = [...serverLogs, ...frontendLogsRef.current].slice(-1000);
      // When socket is connected, trust socket.io for live tool activity state.
      const preserveRealtimeState = socketState === 'connected';
      return normalizeSnapshot({
        ...prev,
        ...pingSnapshot,
        ...(preserveRealtimeState
          ? {
              activeTools: prev.activeTools,
              aiAgents: prev.aiAgents,
              toolProgress: prev.toolProgress,
            }
          : {}),
        logs: mergedLogs,
      });
    });
  }, [pingSnapshot, socketState]);

  // ── Tick for countdown timers ──────────────────────────────────────────
  useEffect(() => {
    const interval = setInterval(() => setNowMs(Date.now()), 250);
    return () => clearInterval(interval);
  }, []);

  // ── Transport ref sync ─────────────────────────────────────────────────
  // biome-ignore lint/correctness/useExhaustiveDependencies: transportRef is a stable ref
  useEffect(() => {
    transportRef.current = snapshot.transport;
  }, [snapshot.transport]);

  // ── Wizard hook ────────────────────────────────────────────────────────
  const wizard = useWizard(snapshot, t, setSnapshot, showError, showSuccess, showInfo);

  // ── Sessions hook ──────────────────────────────────────────────────────
  const sessions = useSessions(snapshot, t, setSnapshot, showSuccess, showInfo, showError);
  const shuttingDown = sessions.sessionActionInFlight === 'shutdown';

  // ── Tools hook ─────────────────────────────────────────────────────────
  const tools = useTools(snapshot, activeLocale);

  // Merge the full tool catalogue (all 82 tools) with realtime activity from
  // the snapshot. Catalogue tools that have never been invoked appear as idle;
  // active tools overlay their in-use status, last result, and call history.
  const mergedTools = useMemo(() => {
    const activeByName = new Map(snapshot.activeTools.map((tool) => [tool.name, tool]));
    const merged = tools.catalogTools.map((catalog) => {
      const active = activeByName.get(catalog.name);
      if (active) return active;
      return {
        name: catalog.name,
        description: catalog.description,
        activeInvocations: 0,
        inUse: false,
      };
    });
    // If the catalogue hasn't loaded yet, fall back to active tools only.
    const base = merged.length > 0 ? merged : snapshot.activeTools;
    // Sort: tools in use first, then by name for stable ordering.
    return [...base].sort((a, b) => {
      if (a.inUse !== b.inUse) return a.inUse ? -1 : 1;
      return a.name.localeCompare(b.name);
    });
  }, [tools.catalogTools, snapshot.activeTools]);

  // ── README hook (project documentation for the About section) ─────────
  const readme = useReadme(activeLocale as Locale);

  // ── Parsed logs ────────────────────────────────────────────────────────
  const parsedLogs = useMemo(
    () => parseLogs(snapshot.logs, activeLocale, t, formatTemplate),
    [snapshot.logs, activeLocale, t],
  );

  // ── Console hook ───────────────────────────────────────────────────────
  const { autoScrollEnabled, setAutoScrollEnabled } = useConsole();

  const {
    autoScrollEnabled: toolProgressAutoScroll,
    setAutoScrollEnabled: setToolProgressAutoScroll,
    toolProgressSimpleBarRef,
    onToolProgressScroll,
    scrollToolProgressToBottom,
  } = useToolProgressScroll(snapshot.toolProgress);

  // ── Clear log handler ──────────────────────────────────────────────────
  const onClearLog = useCallback(async () => {
    try {
      await fetch('/control/log/clear', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: '{}',
      });
    } catch {
      // best-effort
    }
    frontendLogsRef.current = [];
    setSnapshot((prev) => ({ ...prev, logs: [] }));
  }, []);

  // ── Copy log handler ───────────────────────────────────────────────────
  const onCopyLog = useCallback(() => {
    const text = snapshot.logs.join('\n');
    void navigator.clipboard?.writeText(text);
  }, [snapshot.logs]);

  // ── Derived display values ─────────────────────────────────────────────
  const antdTheme = useMemo(() => (themeMode === 'light' ? LIGHT_THEME : DARK_THEME), [themeMode]);

  // Track the server-reported elapsedMs and update the displayed seconds
  // counter every second from a single interval. The refs are updated when
  // a new snapshot arrives; the interval reads them and sets state — this
  // avoids stale-ref jumps during snapshot-triggered re-renders.
  const serverElapsedRef = useRef(0);
  const serverElapsedAtRef = useRef(Date.now());
  const [elapsedSec, setElapsedSec] = useState(0);

  useEffect(() => {
    serverElapsedRef.current = Math.max(0, snapshot.elapsedMs);
    serverElapsedAtRef.current = Date.now();
  }, [snapshot.elapsedMs]);

  useEffect(() => {
    const timer = setInterval(() => {
      const total = serverElapsedRef.current + (Date.now() - serverElapsedAtRef.current);
      setElapsedSec(Math.max(0, Math.round(total / 1000)));
    }, 1000);
    return () => clearInterval(timer);
  }, []);

  const localizedStatusMessage = useMemo(
    () => translateUiLogMessage(snapshot.statusMessage, t, formatTemplate),
    [snapshot.statusMessage, t],
  );

  const currentStepIndex = useMemo(() => {
    if (snapshot.transport === 'usb') {
      return snapshot.phase === 'completed' || snapshot.phase === 'finished' ? 4 : 2;
    }
    if (snapshot.transport !== 'wifi') return 1;
    if (!snapshot.pairingMethod) return 2;
    if (snapshot.phase === 'waiting-connect-endpoint') return 3;
    if (snapshot.phase === 'completed' || snapshot.phase === 'finished') return 4;
    if (snapshot.phase === 'pairing' || snapshot.phase === 'discovering-connect-endpoint') return 3;
    return 2;
  }, [snapshot.transport, snapshot.pairingMethod, snapshot.phase]);

  const adbVersionShort = useMemo(() => {
    const full = adbRuntime?.version || '';
    const versionMatch = full.match(ADB_VERSION_RE);
    return versionMatch ? versionMatch[1] : full;
  }, [adbRuntime?.version]);

  const adbWidgetTitle = adbRuntime?.installed
    ? `${t('adbVersion')}: ${adbRuntime?.version || t('statusOk')}`
    : `${t('adbVersion')}: ${adbRuntime?.message || t('adbMissing')}`;

  const adbWidgetText = adbRuntime?.installed
    ? `${t('adbVersion')}: ${adbRuntime?.version || (adbVersionShort ? `${t('adbProtocolVersion')}: ${adbVersionShort}` : t('statusOk'))}`
    : `${t('adbVersion')}: ${adbRuntime?.message || t('adbMissing')}`;

  const usbAttemptNumber = useMemo(() => {
    const fromStatus = snapshot.statusMessage.match(USB_ATTEMPT_STATUS_RE);
    if (fromStatus) return Number(fromStatus[1]);
    for (let i = snapshot.logs.length - 1; i >= 0; i -= 1) {
      const match = snapshot.logs[i].match(USB_ATTEMPT_LOG_RE);
      if (match) return Number(match[1]);
    }
    return 0;
  }, [snapshot.statusMessage, snapshot.logs]);

  const usbRetryBadgeText = formatTemplate(t('usbRetryBadge'), { attempt: usbAttemptNumber || 1 });

  // ── Connect lookup state ───────────────────────────────────────────────
  const hasSuggestedConnectAddress = Boolean(snapshot.suggestedConnectAddress?.trim());
  const isConnectDiscoveryStep =
    snapshot.transport === 'wifi' &&
    Boolean(snapshot.pairingMethod) &&
    (snapshot.phase === 'discovering-connect-endpoint' ||
      snapshot.phase === 'waiting-connect-endpoint' ||
      snapshot.phase === 'waiting-manual-fallback');

  const connectEndpointAutoDiscoveryFailed =
    isConnectDiscoveryStep && !hasSuggestedConnectAddress && snapshot.showConnectStep;

  const showConnectDiscoveryLoading =
    isConnectDiscoveryStep &&
    !hasSuggestedConnectAddress &&
    !connectEndpointAutoDiscoveryFailed &&
    (snapshot.phase === 'discovering-connect-endpoint' ||
      snapshot.phase === 'waiting-connect-endpoint');

  const { connectLookupInfoVisible, connectLookupInfoFadingOut } = useConnectLookup(
    showConnectDiscoveryLoading,
  );
  const showConnectDiscoveryWarning =
    connectEndpointAutoDiscoveryFailed && !connectLookupInfoVisible;

  const showConnectStep =
    snapshot.transport === 'wifi' && Boolean(snapshot.pairingMethod) && snapshot.showConnectStep;

  const wizardLocked = snapshot.activeSessions.some((session) => session.online !== false);
  const pairingMethodSelectionDisabled =
    wizardLocked ||
    snapshot.transport !== 'wifi' ||
    !(
      snapshot.phase === 'waiting-pairing-method' ||
      (snapshot.phase === 'discovering-pairing-endpoint' && snapshot.pairingMethod === 'qr')
    );

  // ── Display strings ────────────────────────────────────────────────────
  const socketDisplay = getSocketDisplay(socketState, snapshot.transport, t);
  const statusLevelDisplay = getStatusLevelDisplay(snapshot.statusLevel, t);
  const phaseDisplay = getPhaseDisplay(snapshot.phase, t);

  // Auto-collapse the Wizard section when it becomes locked (active sessions
  // present), and auto-expand it when it becomes active again. Only reacts to
  // the locked/unlocked transition so manual toggles by the user are preserved
  // otherwise.
  useEffect(() => {
    if (manuallyToggled.wizard) return;
    setCollapsedSections((prev) => {
      const isCurrentlyCollapsed = Boolean(prev.wizard);
      if (wizardLocked && !isCurrentlyCollapsed) {
        return { ...prev, wizard: true };
      }
      if (!wizardLocked && isCurrentlyCollapsed) {
        return { ...prev, wizard: false };
      }
      return prev;
    });
  }, [wizardLocked, manuallyToggled.wizard]);

  // ── Init locale & theme on mount ───────────────────────────────────────
  // biome-ignore lint/correctness/useExhaustiveDependencies: detectLocale/detectTheme are stable imports; run once on mount
  useEffect(() => {
    setActiveLocale(detectLocale());
    setThemeMode(detectTheme());
  }, []);

  useEffect(() => {
    document.documentElement.setAttribute('data-theme', themeMode);
    document.documentElement.style.colorScheme = themeMode;
  }, [themeMode]);

  // ── Sticky header height ───────────────────────────────────────────────
  // biome-ignore lint/correctness/useExhaustiveDependencies: activeLocale/themeMode/showServerControls are intentional triggers to recalculate layout on UI changes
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
  }, [t]);

  // ─── Render ────────────────────────────────────────────────────────────

  const onShutdownServer = useCallback(async () => {
    setServerShuttingDown(true);
    await sessions.onShutdownServer();
  }, [sessions.onShutdownServer]);

  const onPreviewDevice = useCallback((serial: string) => {
    setSelectedLivePreviewSerial(serial);
    setCollapsedSections((prev) => ({ ...prev, livePreview: false }));
    setManuallyToggled((prev) => ({ ...prev, livePreview: true }));
  }, []);

  // ── Emulator connect from wizard ───────────────────────────────────────
  const [emulatorConnectInFlight, setEmulatorConnectInFlight] = useState(false);
  const onConnectEmulator = useCallback(
    async (avdName: string) => {
      setEmulatorConnectInFlight(true);
      try {
        const res = await fetch(`/emulators/${encodeURIComponent(avdName)}/start`, {
          method: 'POST',
        });
        const data = (await res.json()) as { success: boolean; error?: string };
        if (!data.success) throw new Error(data.error || 'Failed');
        showInfo(t('emulatorStartingConnect'));
        await emulators.refresh();
      } catch (error) {
        showError(t('emulatorsActionError'), error, { t });
      } finally {
        setEmulatorConnectInFlight(false);
      }
    },
    [emulators, showInfo, showError, t],
  );

  const onAutoCloseChange = useCallback((e: { target: { checked: boolean } }) => {
    setAutoCloseOnShutdown(e.target.checked);
  }, []);

  return (
    <ErrorBoundary>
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
              onShutdownServer={onShutdownServer}
              appLogo={appLogo}
            />

            <Row gutter={[0, 0]}>
              <Col xs={24} lg={14} className="main-layout-col main-layout-col-left">
                <AboutSection
                  t={t}
                  readme={readme}
                  collapsed={!!collapsedSections.about}
                  onToggleCollapse={onToggleAbout}
                />

                <SetupSection
                  t={t}
                  collapsed={!!collapsedSections.setup}
                  onToggleCollapse={onToggleSetup}
                />

                <SessionsList
                  t={t}
                  activeSessions={snapshot.activeSessions}
                  sessionActionInFlight={sessions.sessionActionInFlight}
                  onDisconnectSession={sessions.onDisconnectSession}
                  onReconnectSession={sessions.onReconnectSession}
                  onKillSession={sessions.onKillSession}
                  onKillAndNoReconnectSession={sessions.onKillAndNoReconnectSession}
                  collapsed={!!collapsedSections.sessions}
                  onToggleCollapse={onToggleSessions}
                />

                {hasWifiSession && (
                  <WifiQuickConnectSection
                    t={t}
                    quickConnectIp={sessions.quickConnectIp}
                    setQuickConnectIp={sessions.setQuickConnectIp}
                    quickConnectPort={sessions.quickConnectPort}
                    setQuickConnectPort={sessions.setQuickConnectPort}
                    onQuickReconnectEndpoint={sessions.onQuickReconnectEndpoint}
                    sessionActionInFlight={sessions.sessionActionInFlight}
                    collapsed={!!collapsedSections.wifiQuickConnect}
                    onToggleCollapse={onToggleWifiQuickConnect}
                  />
                )}

                <EmulatorsSection
                  t={t}
                  collapsed={!!collapsedSections.emulators}
                  onToggleCollapse={onToggleEmulators}
                  showSuccess={showSuccess}
                  showInfo={showInfo}
                  showError={showError}
                  onPreviewDevice={onPreviewDevice}
                  avds={emulators.avds}
                  listError={emulators.error}
                  loading={emulators.loading}
                  onRefresh={emulators.refresh}
                  socketRef={socketRef}
                />

                <Wizard
                  t={t}
                  snapshot={snapshot}
                  currentStepIndex={currentStepIndex}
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
                  avds={emulators.avds.map((a) => ({
                    name: a.name,
                    running: a.running,
                    serial: a.serial,
                  }))}
                  onConnectEmulator={onConnectEmulator}
                  emulatorConnectInFlight={emulatorConnectInFlight}
                  collapsed={!!collapsedSections.wizard}
                  onToggleCollapse={onToggleWizard}
                />

                <AgentsList
                  t={t}
                  aiAgents={snapshot.aiAgents}
                  collapsed={!!collapsedSections.agents}
                  onToggleCollapse={onToggleAgents}
                  onDisconnectAgent={sessions.onDisconnectAgent}
                  sessionActionInFlight={sessions.sessionActionInFlight}
                />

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
                  collapsed={!!collapsedSections.toolProgress}
                  onToggleCollapse={onToggleToolProgress}
                />

                <ToolsList
                  t={t}
                  activeTools={mergedTools}
                  expandedToolKeys={tools.expandedToolKeys}
                  setExpandedToolKeys={tools.setExpandedToolKeys}
                  toolMdCache={tools.toolMdCache}
                  collapsed={!!collapsedSections.tools}
                  onToggleCollapse={onToggleTools}
                />
              </Col>

              <Col xs={24} lg={10} className="main-layout-col main-layout-col-right">
                <Diagnostics
                  themeMode={themeMode}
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
                  onClearLog={onClearLog}
                  onCopyLog={onCopyLog}
                  isFinished={isFinished}
                  wizardLocked={wizardLocked}
                  hasTrackedSessions={hasTrackedSessions}
                  collapsed={!!collapsedSections.diagnostics}
                  onToggleCollapse={onToggleDiagnostics}
                />

                <LivePreviewSection
                  t={t}
                  collapsed={!!collapsedSections.livePreview}
                  onToggleCollapse={onToggleLivePreview}
                  devices={livePreviewDevices}
                  selectedSerial={selectedLivePreviewSerial}
                  setSelectedSerial={setSelectedLivePreviewSerial}
                  showError={showError}
                />
              </Col>
            </Row>
          </Card>
        </div>
        {serverShuttingDown ? (
          <div className="server-shutdown-overlay">
            <div className="server-shutdown-card">
              <PoweroffOutlined className="server-shutdown-icon" />
              <Typography.Title level={3} className="server-shutdown-title">
                {t('serverStopped')}
              </Typography.Title>
              <Typography.Text type="secondary" className="server-shutdown-message">
                {t('serverStoppedMessage')}
              </Typography.Text>
              <Checkbox
                checked={autoCloseOnShutdown}
                onChange={onAutoCloseChange}
                className="server-shutdown-checkbox"
              >
                {t('autoCloseWindow')}
              </Checkbox>
            </div>
          </div>
        ) : null}
      </ConfigProvider>
    </ErrorBoundary>
  );
}
