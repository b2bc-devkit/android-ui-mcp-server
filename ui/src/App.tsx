/**
 * Root admin UI component.
 *
 * Orchestrates the overall layout, wires together all hooks
 * (`useUiEvents`, `useSnapshotFeed`, `useWizard`, `useSessions`,
 * `useConnectLookup`, `useTools`, `useCollapsedSections`, `useDockLayout`,
 * …), and delegates rendering to dedicated components in `./components/` —
 * the 36px `Header` and the `DockLayout` grid: four tabbed corner panels
 * (leftTop/leftBottom/rightTop/rightBottom) around the center stack,
 * hosting every section as a draggable tool window.
 *
 * The component is intentionally thin — all UI sections are rendered by
 * single-purpose components, and all stateful logic lives in hooks.
 */

import { ConfigProvider } from 'antd';
import {
  lazy,
  Suspense,
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
} from 'react';
import { AboutSection } from './components/AboutSection.js';
import { AgentsList } from './components/AgentsList.js';
import { CommandPalette, type PaletteCommand } from './components/CommandPalette.js';
import { Diagnostics } from './components/Diagnostics.js';
import type { DockHandlers, DockPanelZone, DockSide } from './components/dock.js';
import {
  DockContext,
  DockSection,
  isPanelZone,
  PANEL_ZONE_SIDE,
  PANEL_ZONES,
  resolveActiveTab,
} from './components/dock.js';
import { DockLayout, SECTION_ORDER } from './components/DockLayout.js';
import { EmulatorsSection } from './components/EmulatorsSection.js';
import { ErrorBoundary } from './components/ErrorBoundary.js';
import { Header } from './components/Header.js';
import { McpStatusPill } from './components/McpStatusPill.js';
import { SessionsList } from './components/SessionsList.js';
import { SettingsControl } from './components/SettingsControl.js';
import { SetupSection } from './components/SetupSection.js';
import { StatusBar } from './components/StatusBar.js';
import { ToolProgress } from './components/ToolProgress.js';
import { ToolsList } from './components/ToolsList.js';
import { WifiQuickConnectSection } from './components/WifiQuickConnectSection.js';
import { Wizard } from './components/Wizard.js';
import { useAppUpdate } from './hooks/useAppUpdate.js';
import { useCollapsedSections } from './hooks/useCollapsedSections.js';
import { useDockLayout } from './hooks/useDockLayout.js';
import { useConnectLookup } from './hooks/useConnectLookup.js';
import { useConsole } from './hooks/useConsole.js';
import { useEmulators } from './hooks/useEmulators.js';
import { useErrorToast } from './hooks/useErrorToast.js';
import { useLogBuffer } from './hooks/useLogBuffer.js';
import { useReadme } from './hooks/useReadme.js';
import { useSessions } from './hooks/useSessions.js';
import { useSnapshotFeed } from './hooks/useSnapshotFeed.js';
import { useStableArray } from './hooks/useStableArray.js';
import { useUiEvents } from './hooks/useUiEvents.js';
import { useToolProgressScroll } from './hooks/useToolProgressScroll.js';
import { useTools } from './hooks/useTools.js';
import { useWizard } from './hooks/useWizard.js';
import {
  detectLocale,
  type Locale,
  UI_STRINGS,
} from './i18n/index.js';
import { nativeClient } from './nativeClient.js';
import { DARK_THEME, LIGHT_THEME } from './theme.js';
import type { AdbRuntime, ScrcpyStartupStatus, Snapshot, ThemeMode } from './types.js';
import { EMPTY_SNAPSHOT, EMULATOR_START_PENDING_TIMEOUT_MS } from './types.js';
import { copyTextToClipboard } from './utils/clipboard.js';
import { formatTemplate } from './utils/formatHelpers.js';
import {
  parseLogsIncremental,
  translateUiLogMessage,
  type ParsedLogsCache,
} from './utils/logHelpers.js';
import { getChannelDisplay, getPhaseDisplay, getStatusLevelDisplay } from './utils/phaseHelpers.js';
import { buildLivePreviewDevices } from './utils/livePreviewDevices.js';
import {
  connectFailureRevealsManualStep,
  freshestWizardProgress,
} from './utils/wizardProgress.js';

// The live preview section pulls in @yume-chan/scrcpy-decoder-webcodecs —
// lazy-load it so the decoder stays out of the initial bundle.
const LivePreviewSection = lazy(() =>
  import('./components/LivePreviewSection.js').then((m) => ({
    default: m.LivePreviewSection,
  })),
);

const ADB_VERSION_RE = /(\d+\.\d+\.\d+)/;
const USB_ATTEMPT_STATUS_RE = /(?:Próba USB|USB attempt) #(\d+)/i;
const USB_ATTEMPT_LOG_RE = /(?:Próba USB|USB retry|USB attempt) #(\d+)/i;

/// localStorage keys for the persisted user preferences (theme + locale).
const THEME_STORAGE_KEY = 'android-ui-mcp.theme';
const LOCALE_STORAGE_KEY = 'android-ui-mcp.locale';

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

  // ── UI state ───────────────────────────────────────────────────────────
  const [activeLocale, setActiveLocale] = useState('pl');
  const [themeMode, setThemeMode] = useState<ThemeMode>('dark');
  const [commandPaletteOpen, setCommandPaletteOpen] = useState(false);

  const openCommandPalette = useCallback(() => setCommandPaletteOpen(true), []);
  const closeCommandPalette = useCallback(() => setCommandPaletteOpen(false), []);

  // Global ⌘K / Ctrl+K shortcut — the palette is reachable from anywhere in
  // the window, including while typing in an input.
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === 'k') {
        event.preventDefault();
        setCommandPaletteOpen((prev) => !prev);
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, []);

  // ── Live Preview (scrcpy) ──────────────────────────────────────────────
  // Serials with an open preview tab — any number of devices can stream
  // simultaneously, one independent panel (decoder + session) per serial.
  // Inactive panels stay mounted so tab switches never kill a session.
  const [livePreviewSerials, setLivePreviewSerials] = useState<string[]>([]);
  const [activeLivePreview, setActiveLivePreview] = useState<string | null>(null);

  // ── i18n ───────────────────────────────────────────────────────────────
  // Theme and locale choices persist in localStorage — an explicit user
  // pick wins over the OS-level detection on the next launch.
  const detectTheme = (): ThemeMode => {
    try {
      const stored = window.localStorage.getItem(THEME_STORAGE_KEY);
      if (stored === 'dark' || stored === 'light') return stored;
    } catch {
      // localStorage unavailable (e.g. hardened webview) — fall through.
    }
    return window.matchMedia?.('(prefers-color-scheme: dark)').matches ? 'dark' : 'light';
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

  // ── Referentially-stable snapshot slices ───────────────────────────────
  // Snapshot pushes recreate every array; keep previous references when the
  // content is identical so memoized sections bail out on unrelated pushes.
  const activeSessions = useStableArray(snapshot.activeSessions);
  const aiAgents = useStableArray(snapshot.aiAgents);
  const activeTools = useStableArray(snapshot.activeTools);
  const toolProgress = useStableArray(snapshot.toolProgress ?? []);

  // ── Derived state ──────────────────────────────────────────────────────
  const isFinished = useMemo(
    () => snapshot.phase === 'finished' || snapshot.phase === 'completed',
    [snapshot.phase],
  );
  const hasTrackedSessions = useMemo(
    () => activeSessions.length > 0,
    [activeSessions],
  );
  // Whether at least one active WiFi session exists — the quick WiFi reconnect
  // section is only shown when a device has been paired via WiFi before.
  const hasWifiSession = useMemo(
    () => activeSessions.some((s) => s.transport === 'wifi'),
    [activeSessions],
  );
  // ── Error toast system ─────────────────────────────────────────────────
  const { showError, showSuccess, showInfo, dismissError } = useErrorToast();

  // ── Application updater (Homebrew on macOS) ────────────────────────────
  const {
    status: appUpdateStatus,
    checkNow: checkAppUpdate,
    installUpdate: installAppUpdate,
    restartToUpdate: restartAppUpdate,
    uninstall: uninstallApp,
  } = useAppUpdate();

  // ── Diagnostics log (kept outside the snapshot, batched per frame) ─────
  const { logs, appendLog, replaceServerLogs, clearLogs } = useLogBuffer();

  // ── Native UI event channel ──────────────────────────────────────────
  const { channelState, eventBusRef, transportRef } = useUiEvents(
    (next, hasLogs) => {
      if (hasLogs) replaceServerLogs(next.logs);
      setSnapshot((previous) => ({
        ...next,
        wizardProgress: freshestWizardProgress(previous.wizardProgress, next.wizardProgress),
        logs: EMPTY_SNAPSHOT.logs,
      }));
    },
    appendLog,
    (msg) => {
      showError(`${t('channelError')}: ${msg}`, msg, { t });
    },
    (wizardProgress) => {
      setSnapshot((previous) => ({
        ...previous,
        wizardProgress: freshestWizardProgress(previous.wizardProgress, wizardProgress),
      }));
    },
  );

  // ── Emulators (native event bus) ─────────────────────────────────────
  const emulators = useEmulators(eventBusRef);

  // Live-preview device picker: AVD names enrich the generic model label
  // (`sdk_gphone64_x86_64`) so emulator rows match the Emulators section.
  const livePreviewDevices = useMemo(
    () => buildLivePreviewDevices(activeSessions, emulators.avds),
    [activeSessions, emulators.avds],
  );

  // Per-serial live-preview startup progress — feeds each panel's centered
  // boot/startup overlay (e.g. a still-booting emulator).
  const livePreviewStartup = useMemo(() => {
    const map = new Map<string, ScrcpyStartupStatus>();
    for (const session of activeSessions) {
      if (session.serial && session.scrcpyStartup) {
        map.set(session.serial, session.scrcpyStartup);
      }
    }
    return map;
  }, [activeSessions]);

  const wizardAvds = useMemo(
    () =>
      emulators.avds.map((a) => ({
        name: a.name,
        running: a.running,
        serial: a.serial,
      })),
    [emulators.avds],
  );

  // ── Wizard lock ────────────────────────────────────────────────────────
  const wizardLocked = activeSessions.some((session) => session.online !== false);
  const pairingMethodSelectionDisabled =
    wizardLocked ||
    snapshot.transport !== 'wifi' ||
    !(
      snapshot.phase === 'waiting-pairing-method' ||
      (snapshot.phase === 'discovering-pairing-endpoint' && snapshot.pairingMethod === 'qr')
    );

  // ── Section collapse state ─────────────────────────────────────────────
  const { collapsed: collapsedSections, toggleSection, expandSection } =
    useCollapsedSections(snapshot, wizardLocked);

  // ── Dock layout (drag & drop tool windows between edge zones) ─────────
  const dock = useDockLayout();

  // Stable per-section collapse toggles (section components receive
  // ready-made `onToggleCollapse` callbacks; `toggleSection` itself is a
  // stable useCallback so the memoized map never goes stale).
  const sectionToggles = useMemo(() => {
    const toggles: Record<string, () => void> = {};
    for (const id of [
      'sessions',
      'wifiQuickConnect',
      'emulators',
      'wizard',
      'agents',
      'tools',
      'toolProgress',
      'setup',
      'about',
      'livePreview',
      'diagnostics',
    ]) {
      toggles[id] = () => toggleSection(id);
    }
    return toggles;
  }, [toggleSection]);

  // ── Tabbed corner panels ───────────────────────────────────────────────
  // Section ids per panel — mirrors DockLayout's `elements[id] != null`
  // filter (only `wifiQuickConnect` renders conditionally).
  const panelIds = useMemo(() => {
    const pick = (zone: DockPanelZone) =>
      SECTION_ORDER.filter(
        (id) => dock.layout[id] === zone && (id !== 'wifiQuickConnect' || hasWifiSession),
      );
    return {
      leftTop: pick('leftTop'),
      leftBottom: pick('leftBottom'),
      rightTop: pick('rightTop'),
      rightBottom: pick('rightBottom'),
    };
  }, [dock.layout, hasWifiSession]);

  // Default tab per panel: Connected Devices when a device is attached,
  // otherwise the connect wizard; fixed defaults elsewhere.
  const defaultTabs = useMemo<Record<DockPanelZone, string>>(
    () => ({
      leftTop: hasTrackedSessions ? 'sessions' : 'wizard',
      leftBottom: 'agents',
      rightTop: 'diagnostics',
      rightBottom: 'emulators',
    }),
    [hasTrackedSessions],
  );

  // Effective tab = persisted manual choice → panel default → first section.
  const effectiveTabs = useMemo(() => {
    const tabs = {} as Record<DockPanelZone, string | null>;
    for (const zone of PANEL_ZONES) {
      tabs[zone] = resolveActiveTab(panelIds[zone], dock.activeTabs[zone], defaultTabs[zone]);
    }
    return tabs;
  }, [panelIds, dock.activeTabs, defaultTabs]);

  // ── Column collapse / edge icon strips ─────────────────────────────────
  // Icon click on a collapsed column → expand it and open that tab; click on
  // the panel's active tab → collapse the column to the strip; click on any
  // other tab → switch the panel to it (IntelliJ tool-window buttons).
  const onStripIconClick = useCallback(
    (zone: DockPanelZone, id: string) => {
      const side = PANEL_ZONE_SIDE[zone];
      if (dock.isColumnCollapsed(side)) {
        dock.setColumnCollapsed(side, false);
        dock.setActiveTab(zone, id);
        expandSection(id);
      } else if (effectiveTabs[zone] === id) {
        dock.setColumnCollapsed(side, true);
      } else {
        dock.setActiveTab(zone, id);
        expandSection(id);
      }
    },
    [dock, expandSection, effectiveTabs],
  );

  const onColumnCollapse = useCallback(
    (side: DockSide) => dock.setColumnCollapsed(side, true),
    [dock],
  );

  const onToggleLeftPane = useCallback(() => dock.toggleColumn('left'), [dock]);
  const onToggleRightPane = useCallback(() => dock.toggleColumn('right'), [dock]);
  const onResetDockLayout = useCallback(() => dock.resetLayout(), [dock]);

  // Memoized context value — without it every App render would publish a new
  // `dock` object and force every `CollapsibleSection` consumer to re-render,
  // defeating the memoized sections. Only the drag lifecycle is exposed.
  const { draggingId, hoverZone, beginPointerDrag, moveTo } = dock;
  const dockHandlers = useMemo<DockHandlers>(
    () => ({ draggingId, hoverZone, beginPointerDrag, moveTo }),
    [draggingId, hoverZone, beginPointerDrag, moveTo],
  );

  // Whether the left column still hosts any rendered section — when it
  // empties, the collapsible left panel unmounts and the collapsed flag
  // resets so the topbar toggle stays in sync.
  const hasLeftSections = useMemo(
    () => panelIds.leftTop.length + panelIds.leftBottom.length > 0,
    [panelIds],
  );

  useEffect(() => {
    if (!hasLeftSections) dock.setColumnCollapsed('left', false);
  }, [hasLeftSections, dock]);

  // ── Snapshot data sources (bootstrap, polling, ADB runtime events) ────
  const { bootstrapData } = useSnapshotFeed({
    t,
    setSnapshot,
    replaceServerLogs,
    setQrImage,
    setServiceName,
    setAdbRuntime,
    channelState,
    eventBusRef,
    phase: snapshot.phase,
    pairingMethod: snapshot.pairingMethod,
    showError,
  });

  // ── Transport ref sync ─────────────────────────────────────────────────
  useEffect(() => {
    transportRef.current = snapshot.transport;
  }, [snapshot.transport, transportRef]);

  // ── Wizard hook ────────────────────────────────────────────────────────
  const wizard = useWizard(
    snapshot,
    t,
    setSnapshot,
    showError,
    showSuccess,
    showInfo,
    setQrImage,
    setServiceName,
    dismissError,
  );

  // ── Sessions hook ──────────────────────────────────────────────────────
  const sessions = useSessions(snapshot, t, setSnapshot, showSuccess, showInfo, showError);

  // ── Tools hook ─────────────────────────────────────────────────────────
  const tools = useTools(snapshot, activeLocale);

  // Merge the full tool catalogue (all 82 tools) with realtime activity from
  // the snapshot. Catalogue tools that have never been invoked appear as idle;
  // active tools overlay their in-use status, last result, and call history.
  const mergedTools = useMemo(() => {
    const activeByName = new Map(activeTools.map((tool) => [tool.name, tool]));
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
    const base = merged.length > 0 ? merged : activeTools;
    // Sort: tools in use first, then by name for stable ordering.
    return [...base].toSorted((a, b) => {
      if (a.inUse !== b.inUse) return a.inUse ? -1 : 1;
      return a.name.localeCompare(b.name);
    });
  }, [tools.catalogTools, activeTools]);

  // ── README hook (project documentation for the About section) ─────────
  const readme = useReadme(activeLocale as Locale);

  // ── Parsed logs ────────────────────────────────────────────────────────
  // `logs` comes from `useLogBuffer` (batched per frame) — `snapshot.logs`
  // is always empty because server log lines are diverted into the buffer.
  // Incremental parse: the unchanged prefix is reused, so each flush only
  // parses newly appended lines instead of re-parsing all 1000.
  const parsedLogsCacheRef = useRef<ParsedLogsCache>({ logs: [], parsed: [] });
  const parsedLogs = useMemo(() => {
    parsedLogsCacheRef.current = parseLogsIncremental(
      parsedLogsCacheRef.current,
      logs,
      activeLocale,
      t,
      formatTemplate,
    );
    return parsedLogsCacheRef.current.parsed;
  }, [logs, activeLocale, t]);

  // ── Console hook ───────────────────────────────────────────────────────
  const { autoScrollEnabled, setAutoScrollEnabled } = useConsole();

  const {
    autoScrollEnabled: toolProgressAutoScroll,
    setAutoScrollEnabled: setToolProgressAutoScroll,
    toolProgressSimpleBarRef,
    onToolProgressScroll,
    scrollToolProgressToBottom,
  } = useToolProgressScroll(toolProgress);

  // ── Clear log handler ──────────────────────────────────────────────────
  const onClearLog = useCallback(async () => {
    try {
      await nativeClient.command('control.log.clear', {});
    } catch {
      // best-effort
    }
    clearLogs();
  }, [clearLogs]);

  // ── Copy log handler ───────────────────────────────────────────────────
  const onCopyLog = useCallback(() => {
    copyTextToClipboard(logs.join('\n'));
  }, [logs]);

  // ── Derived display values ─────────────────────────────────────────────
  const antdTheme = themeMode === 'light' ? LIGHT_THEME : DARK_THEME;

  const localizedStatusMessage = useMemo(
    () => translateUiLogMessage(snapshot.statusMessage, t, formatTemplate),
    [snapshot.statusMessage, t],
  );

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
    for (let i = logs.length - 1; i >= 0; i -= 1) {
      const match = logs[i].match(USB_ATTEMPT_LOG_RE);
      if (match) return Number(match[1]);
    }
    return 0;
  }, [snapshot.statusMessage, logs]);

  const usbRetryBadgeText = formatTemplate(t('usbRetryBadge'), { attempt: usbAttemptNumber || 1 });

  // ── Connect lookup state ───────────────────────────────────────────────
  const hasSuggestedConnectAddress = Boolean(snapshot.suggestedConnectAddress?.trim());
  const isConnectDiscoveryStep =
    snapshot.transport === 'wifi' &&
    Boolean(snapshot.pairingMethod) &&
    (snapshot.phase === 'discovering-connect-endpoint' ||
      snapshot.phase === 'waiting-connect-endpoint' ||
      snapshot.phase === 'waiting-manual-fallback');

  const connectDiscoveryTimedOut =
    snapshot.wizardProgress.failureKind === 'connect-discovery-timeout';

  const showConnectDiscoveryLoading =
    isConnectDiscoveryStep &&
    !hasSuggestedConnectAddress &&
    !connectDiscoveryTimedOut &&
    (snapshot.phase === 'discovering-connect-endpoint' ||
      snapshot.phase === 'waiting-connect-endpoint');

  const { connectLookupInfoVisible, connectLookupInfoFadingOut } = useConnectLookup(
    showConnectDiscoveryLoading,
  );

  const showConnectStep =
    snapshot.transport === 'wifi' &&
    Boolean(snapshot.pairingMethod) &&
    (snapshot.showConnectStep || connectFailureRevealsManualStep(snapshot.wizardProgress));

  // ── Display strings ────────────────────────────────────────────────────
  const channelDisplay = getChannelDisplay(channelState, snapshot.transport, t);
  const statusLevelDisplay = getStatusLevelDisplay(snapshot.statusLevel, t);
  const phaseDisplay = getPhaseDisplay(snapshot.phase, t);

  // ── Init locale & theme on mount ───────────────────────────────────────
  // oxlint-disable-next-line react-hooks/exhaustive-deps
  useEffect(() => {
    let storedLocale: string | null = null;
    try {
      storedLocale = window.localStorage.getItem(LOCALE_STORAGE_KEY);
    } catch {
      storedLocale = null;
    }
    setActiveLocale(
      storedLocale && storedLocale in UI_STRINGS ? storedLocale : detectLocale(),
    );
    setThemeMode(detectTheme());
  }, []);

  useEffect(() => {
    document.documentElement.setAttribute('data-theme', themeMode);
    document.documentElement.style.colorScheme = themeMode;
  }, [themeMode]);

  // ── Document title ─────────────────────────────────────────────────────
  useEffect(() => {
    document.title = t('title');
  }, [t]);

  // ─── Render ────────────────────────────────────────────────────────────

  const onShutdownServer = useCallback(async () => {
    await sessions.onShutdownServer();
  }, [sessions]);

  const onShutdownServerClick = useCallback(() => {
    void onShutdownServer();
  }, [onShutdownServer]);

  const onLocaleChange = useCallback((locale: Locale) => {
    setActiveLocale(locale);
    try {
      window.localStorage.setItem(LOCALE_STORAGE_KEY, locale);
    } catch {
      // Persistence is best-effort — the in-memory choice still applies.
    }
  }, []);

  /// Theme setter that additionally persists the explicit user choice.
  const onThemeChange = useCallback((mode: ThemeMode) => {
    setThemeMode(mode);
    try {
      window.localStorage.setItem(THEME_STORAGE_KEY, mode);
    } catch {
      // Persistence is best-effort — the in-memory choice still applies.
    }
  }, []);

  const onAppUpdateCheck = useCallback(() => {
    void checkAppUpdate().catch((error: unknown) => {
      showError(t('updateActionFailed'), error, { t });
    });
  }, [checkAppUpdate, showError, t]);

  const onAppUpdateInstall = useCallback(() => {
    void installAppUpdate().catch((error: unknown) => {
      showError(t('updateActionFailed'), error, { t });
    });
  }, [installAppUpdate, showError, t]);

  const onAppUpdateRestart = useCallback(() => {
    void restartAppUpdate().catch((error: unknown) => {
      showError(t('updateActionFailed'), error, { t });
    });
  }, [restartAppUpdate, showError, t]);

  const onAppUpdateUninstall = useCallback(() => {
    void uninstallApp().catch((error: unknown) => {
      showError(t('updateActionFailed'), error, { t });
    });
  }, [uninstallApp, showError, t]);


  // Destructured so the callback deps stay referentially stable — the `dock`
  // object itself is rebuilt every render and would defeat memoization.
  const {
    layout: dockLayout,
    isColumnCollapsed,
    setColumnCollapsed,
    setActiveTab,
  } = dock;
  const openLivePreview = useCallback((serial: string) => {
    setLivePreviewSerials((prev) => (prev.includes(serial) ? prev : [...prev, serial]));
    setActiveLivePreview(serial);
  }, []);

  const closeLivePreview = useCallback((serial: string) => {
    setLivePreviewSerials((prev) => prev.filter((s) => s !== serial));
  }, []);

  // Auto-open a live-preview tab the moment a starting emulator's serial
  // appears — the panel's startup overlay shows boot progress while the
  // backend waits for the device to become usable. Seeded on the first
  // observation so emulators already running at app launch don't open
  // tabs unprompted.
  const seenRunningSerialsRef = useRef<Set<string> | null>(null);
  useEffect(() => {
    const prev = seenRunningSerialsRef.current;
    const current = new Set<string>();
    for (const avd of emulators.avds) {
      if (avd.running && avd.serial) current.add(avd.serial);
    }
    if (prev != null) {
      for (const serial of current) {
        if (!prev.has(serial)) openLivePreview(serial);
      }
    }
    seenRunningSerialsRef.current = current;
  }, [emulators.avds, openLivePreview]);

  const onPreviewDevice = useCallback(
    (serial: string) => {
      console.debug(`[App] onPreviewDevice: serial=${serial}`);
      openLivePreview(serial);
      // Expanding the section alone is not enough when livePreview was dragged
      // into a tabbed panel — expand a collapsed column and make it the
      // visible tab so the preview is actually shown.
      const zone = dockLayout.livePreview;
      if (zone && isPanelZone(zone)) {
        const side = PANEL_ZONE_SIDE[zone];
        if (isColumnCollapsed(side)) setColumnCollapsed(side, false);
        setActiveTab(zone, 'livePreview');
      }
      expandSection('livePreview');
    },
    [
      expandSection,
      dockLayout,
      isColumnCollapsed,
      setColumnCollapsed,
      setActiveTab,
      openLivePreview,
    ],
  );

  // A preview for a device that disappeared (emulator stopped, ADB gone) can
  // never restart — close its panel instead of leaving a dead card behind.
  useEffect(() => {
    setLivePreviewSerials((prev) =>
      prev.some((s) => !livePreviewDevices.some((d) => d.serial === s))
        ? prev.filter((s) => livePreviewDevices.some((d) => d.serial === s))
        : prev,
    );
  }, [livePreviewDevices]);

  // Keep the active tab bound to an open panel — fall back to the most
  // recently opened serial when the active one is closed or pruned.
  useEffect(() => {
    setActiveLivePreview((prev) =>
      prev != null && livePreviewSerials.includes(prev)
        ? prev
        : (livePreviewSerials[livePreviewSerials.length - 1] ?? null),
    );
  }, [livePreviewSerials]);

  // ── Command palette commands ───────────────────────────────────────────
  const paletteCommands = useMemo<PaletteCommand[]>(() => {
    const commands: PaletteCommand[] = [
      {
        id: 'toggle-theme',
        title: t('cmdToggleTheme'),
        icon: 'color-mode',
        keywords: 'dark light theme mode appearance',
        run: () => onThemeChange(themeMode === 'dark' ? 'light' : 'dark'),
      },
      {
        id: 'copy-logs',
        title: t('copyLog'),
        icon: 'copy',
        keywords: 'copy log diagnostics clipboard',
        run: onCopyLog,
      },
      {
        id: 'clear-logs',
        title: t('clearLog'),
        icon: 'clear-all',
        keywords: 'clear log diagnostics',
        run: () => void onClearLog(),
      },
      {
        id: 'restart-mcp',
        title: t('mcpRestartServer'),
        icon: 'debug-restart',
        keywords: 'mcp server restart listener',
        run: () => {
          void nativeClient.command('control.mcp.restart').then(
            () => showSuccess(t('mcpRestartRequested')),
            (error: unknown) => showError(String(error), error, { t }),
          );
        },
      },
      {
        id: 'stop-server',
        title: t('stopMcpServer'),
        icon: 'debug-stop',
        keywords: 'stop quit exit shutdown mcp server',
        run: () => void onShutdownServer(),
      },
      {
        id: 'check-updates',
        title: t('updateCheckForUpdates'),
        icon: 'cloud-download',
        keywords: 'update version upgrade check',
        run: onAppUpdateCheck,
      },
      {
        id: 'toggle-left-panel',
        title: t('cmdToggleLeftPanel'),
        icon: 'layout-sidebar-left',
        keywords: 'panel sidebar left hide show',
        run: onToggleLeftPane,
      },
      {
        id: 'toggle-right-panel',
        title: t('cmdToggleRightPanel'),
        icon: 'layout-sidebar-right',
        keywords: 'panel sidebar right hide show',
        run: onToggleRightPane,
      },
      {
        id: 'reset-layout',
        title: t('restoreDefaultLayout'),
        icon: 'discard',
        keywords: 'layout reset restore dock default',
        run: onResetDockLayout,
      },
    ];
    for (const device of livePreviewDevices) {
      commands.push({
        id: `preview-${device.serial}`,
        title: formatTemplate(t('cmdStartPreview'), { device: device.label }),
        icon: 'device-camera-video',
        keywords: `live preview device stream ${device.serial} ${device.label}`.toLowerCase(),
        run: () => onPreviewDevice(device.serial),
      });
    }
    return commands;
  }, [
    t,
    themeMode,
    onThemeChange,
    onCopyLog,
    onClearLog,
    onShutdownServer,
    onAppUpdateCheck,
    onToggleLeftPane,
    onToggleRightPane,
    onResetDockLayout,
    livePreviewDevices,
    onPreviewDevice,
    showSuccess,
    showError,
  ]);

  // ── Emulator connect from wizard ───────────────────────────────────────
  // The in-flight flag stays up until the pushed AVD list reports the
  // emulator as `running` — `emulators.start` resolves as soon as the
  // process is spawned, but ADB only registers the new serial a few
  // seconds later. `connectTimeoutRef` is the failsafe that releases the
  // button if no matching update ever arrives.
  const [emulatorConnectInFlight, setEmulatorConnectInFlight] = useState(false);
  const connectTargetRef = useRef<string | null>(null);
  const connectTimeoutRef = useRef<number | null>(null);

  const clearEmulatorConnect = useCallback(() => {
    connectTargetRef.current = null;
    if (connectTimeoutRef.current !== null) {
      window.clearTimeout(connectTimeoutRef.current);
      connectTimeoutRef.current = null;
    }
    setEmulatorConnectInFlight(false);
  }, []);

  useEffect(() => {
    const target = connectTargetRef.current;
    if (target && emulators.avds.some((a) => a.name === target && a.running)) {
      clearEmulatorConnect();
    }
  }, [emulators.avds, clearEmulatorConnect]);

  useEffect(
    () => () => {
      if (connectTimeoutRef.current !== null) {
        window.clearTimeout(connectTimeoutRef.current);
      }
    },
    [],
  );

  const onConnectEmulator = useCallback(
    async (avdName: string) => {
      console.debug(`[App] onConnectEmulator: avdName=${avdName}`);
      setEmulatorConnectInFlight(true);
      try {
        const data = await nativeClient.command<{ success: boolean; error?: string }>(
          'emulators.start',
          { name: avdName },
        );
        if (!data.success) throw new Error(data.error || 'Failed');
        showInfo(t('emulatorStartingConnect'));
        if (emulators.avds.some((a) => a.name === avdName && a.running)) {
          setEmulatorConnectInFlight(false);
        } else {
          connectTargetRef.current = avdName;
          connectTimeoutRef.current = window.setTimeout(
            clearEmulatorConnect,
            EMULATOR_START_PENDING_TIMEOUT_MS,
          );
        }
        await emulators.refresh();
      } catch (error) {
        console.error(`[App] onConnectEmulator: failed for '${avdName}':`, error);
        showError(t('emulatorsActionError'), error, { t });
        clearEmulatorConnect();
      }
    },
    [emulators, showInfo, showError, t, clearEmulatorConnect],
  );

  const connectDiscovery = useMemo(
    () => ({
      hasSuggestedConnectAddress,
      isConnectDiscoveryStep,
      showConnectStep,
      showConnectDiscoveryLoading,
      connectLookupInfoVisible,
      connectLookupInfoFadingOut,
    }),
    [
      hasSuggestedConnectAddress,
      isConnectDiscoveryStep,
      showConnectStep,
      showConnectDiscoveryLoading,
      connectLookupInfoVisible,
      connectLookupInfoFadingOut,
    ],
  );

  // ── Section elements (dockable tool windows) ──────────────────────────
  // Each section is wrapped in a `DockSection` provider so its
  // `CollapsibleSection` title becomes a drag handle. Elements are rebuilt
  // every render — cheap JSX, reconciliation keeps component state.
  // oxlint-disable-next-line react-perf/jsx-no-new-object-as-prop -- rebuilt every render together with the sections' own props; DockLayout is not memoized so there is no wasted-render hazard
  const sectionElements: Record<string, React.ReactNode> = {
    sessions: (
      <DockSection id="sessions">
        <SessionsList
          t={t}
          activeSessions={activeSessions}
          sessionActionInFlight={sessions.sessionActionInFlight}
          onDisconnectSession={sessions.onDisconnectSession}
          onReconnectSession={sessions.onReconnectSession}
          onKillSession={sessions.onKillSession}
          onKillAndNoReconnectSession={sessions.onKillAndNoReconnectSession}
          previewSerials={livePreviewSerials}
          onPreviewSession={onPreviewDevice}
          collapsed={!!collapsedSections.sessions}
          onToggleCollapse={sectionToggles.sessions}
        />
      </DockSection>
    ),
    wifiQuickConnect: hasWifiSession ? (
      <DockSection id="wifiQuickConnect">
        <WifiQuickConnectSection
          t={t}
          quickConnectIp={sessions.quickConnectIp}
          setQuickConnectIp={sessions.setQuickConnectIp}
          quickConnectPort={sessions.quickConnectPort}
          setQuickConnectPort={sessions.setQuickConnectPort}
          onQuickReconnectEndpoint={sessions.onQuickReconnectEndpoint}
          sessionActionInFlight={sessions.sessionActionInFlight}
          collapsed={!!collapsedSections.wifiQuickConnect}
          onToggleCollapse={sectionToggles.wifiQuickConnect}
        />
      </DockSection>
    ) : null,
    emulators: (
      <DockSection id="emulators">
        <EmulatorsSection
          t={t}
          collapsed={!!collapsedSections.emulators}
          onToggleCollapse={sectionToggles.emulators}
          showSuccess={showSuccess}
          showInfo={showInfo}
          showError={showError}
          onPreviewDevice={onPreviewDevice}
          avds={emulators.avds}
          listError={emulators.error}
          loading={emulators.loading}
          onRefresh={emulators.refresh}
          eventBusRef={eventBusRef}
        />
      </DockSection>
    ),
    wizard: (
      <DockSection id="wizard">
        <Wizard
          t={t}
          transport={snapshot.transport}
          pairingMethod={snapshot.pairingMethod}
          wizardProgress={snapshot.wizardProgress}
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
          onRegenerateQr={wizard.onRegenerateQr}
          wizardLocked={wizardLocked}
          pairingMethodSelectionDisabled={pairingMethodSelectionDisabled}
          showConnectStep={connectDiscovery.showConnectStep}
          hasSuggestedConnectAddress={connectDiscovery.hasSuggestedConnectAddress}
          isConnectDiscoveryStep={connectDiscovery.isConnectDiscoveryStep}
          showConnectDiscoveryLoading={connectDiscovery.showConnectDiscoveryLoading}
          connectLookupInfoVisible={connectDiscovery.connectLookupInfoVisible}
          connectLookupInfoFadingOut={connectDiscovery.connectLookupInfoFadingOut}
          usbRetryBadgeText={usbRetryBadgeText}
          usbAttemptNumber={usbAttemptNumber}
          avds={wizardAvds}
          onConnectEmulator={onConnectEmulator}
          emulatorConnectInFlight={emulatorConnectInFlight}
          wizardActionInFlight={wizard.wizardActionInFlight}
          collapsed={!!collapsedSections.wizard}
          onToggleCollapse={sectionToggles.wizard}
        />
      </DockSection>
    ),
    agents: (
      <DockSection id="agents">
        <AgentsList
          t={t}
          aiAgents={aiAgents}
          collapsed={!!collapsedSections.agents}
          onToggleCollapse={sectionToggles.agents}
          onDisconnectAgent={sessions.onDisconnectAgent}
          sessionActionInFlight={sessions.sessionActionInFlight}
        />
      </DockSection>
    ),
    tools: (
      <DockSection id="tools">
        <ToolsList
          t={t}
          activeTools={mergedTools}
          expandedToolKeys={tools.expandedToolKeys}
          setExpandedToolKeys={tools.setExpandedToolKeys}
          toolMdCache={tools.toolMdCache}
          collapsed={!!collapsedSections.tools}
          onToggleCollapse={sectionToggles.tools}
        />
      </DockSection>
    ),
    toolProgress: (
      <DockSection id="toolProgress">
        <ToolProgress
          t={t}
          toolProgress={toolProgress}
          expandedCollapsedToolKeys={tools.expandedCollapsedToolKeys}
          setExpandedCollapsedToolKeys={tools.setExpandedCollapsedToolKeys}
          autoScrollEnabled={toolProgressAutoScroll}
          setAutoScrollEnabled={setToolProgressAutoScroll}
          toolProgressSimpleBarRef={toolProgressSimpleBarRef}
          onToolProgressScroll={onToolProgressScroll}
          scrollToolProgressToBottom={scrollToolProgressToBottom}
          collapsed={!!collapsedSections.toolProgress}
          onToggleCollapse={sectionToggles.toolProgress}
        />
      </DockSection>
    ),
    setup: (
      <DockSection id="setup">
        <SetupSection
          t={t}
          collapsed={!!collapsedSections.setup}
          onToggleCollapse={sectionToggles.setup}
        />
      </DockSection>
    ),
    about: (
      <DockSection id="about">
        <AboutSection
          t={t}
          readme={readme}
          collapsed={!!collapsedSections.about}
          onToggleCollapse={sectionToggles.about}
          appVersion={bootstrapData?.appVersion}
        />
      </DockSection>
    ),
    livePreview: (
      <DockSection id="livePreview">
        <Suspense fallback={<div className="pane-preview" />}>
          <LivePreviewSection
            t={t}
            collapsed={!!collapsedSections.livePreview}
            onToggleCollapse={sectionToggles.livePreview}
            devices={livePreviewDevices}
            openSerials={livePreviewSerials}
            activeSerial={activeLivePreview}
            onActivatePreview={setActiveLivePreview}
            onOpenPreview={openLivePreview}
            onClosePreview={closeLivePreview}
            startupBySerial={livePreviewStartup}
          />
        </Suspense>
      </DockSection>
    ),
    diagnostics: (
      <DockSection id="diagnostics">
        <Diagnostics
          themeMode={themeMode}
          t={t}
          statusLevelDisplay={statusLevelDisplay}
          statusLevel={snapshot.statusLevel}
          phaseDisplay={phaseDisplay}
          phase={snapshot.phase}
          localizedStatusMessage={localizedStatusMessage}
          parsedLogs={parsedLogs}
          autoScrollEnabled={autoScrollEnabled}
          setAutoScrollEnabled={setAutoScrollEnabled}
          onClearLog={onClearLog}
          onCopyLog={onCopyLog}
          isFinished={isFinished}
          wizardLocked={wizardLocked}
          collapsed={!!collapsedSections.diagnostics}
          onToggleCollapse={sectionToggles.diagnostics}
        />
      </DockSection>
    ),
  };

  return (
    <ErrorBoundary>
      <ConfigProvider theme={antdTheme}>
        <div className="app-root">
          <Header
            t={t}
            leftPaneCollapsed={dock.isColumnCollapsed('left')}
            onToggleLeftPane={onToggleLeftPane}
            rightPaneCollapsed={dock.isColumnCollapsed('right')}
            onToggleRightPane={onToggleRightPane}
            dockRearranged={!dock.isDefaultLayout}
            onResetDockLayout={onResetDockLayout}
            onOpenCommandPalette={openCommandPalette}
            mcpControl={
              <McpStatusPill
                t={t}
                channelState={channelState}
                onShutdownServer={onShutdownServerClick}
                showSuccess={showSuccess}
                showError={showError}
              />
            }
            settingsControl={
              <SettingsControl
                t={t}
                activeLocale={activeLocale}
                onLocaleChange={onLocaleChange}
                themeMode={themeMode}
                onThemeChange={onThemeChange}
              />
            }
          />

          <div className="app-body">
            <DockContext.Provider value={dockHandlers}>
              <DockLayout
                elements={sectionElements}
                layout={dock.layout}
                activeTabs={effectiveTabs}
                collapsedColumns={dock.collapsedColumns}
                collapsedSections={collapsedSections}
                onColumnCollapse={onColumnCollapse}
                onStripIconClick={onStripIconClick}
                t={t}
              />
            </DockContext.Provider>
          </div>

          <StatusBar
            t={t}
            activeSessions={activeSessions}
            adbRuntime={adbRuntime}
            adbWidgetTitle={adbWidgetTitle}
            adbWidgetText={adbWidgetText}
            uiAutomatorEnabled={snapshot.uiAutomatorEnabled}
            channelState={channelState}
            channelDisplay={channelDisplay}
            elapsedMs={snapshot.elapsedMs}
            appUpdateStatus={appUpdateStatus}
            onCheckUpdate={onAppUpdateCheck}
            onInstallUpdate={onAppUpdateInstall}
            onRestartUpdate={onAppUpdateRestart}
            onUninstall={onAppUpdateUninstall}
          />

          <CommandPalette
            t={t}
            open={commandPaletteOpen}
            onClose={closeCommandPalette}
            commands={paletteCommands}
          />
        </div>
      </ConfigProvider>
    </ErrorBoundary>
  );
}
