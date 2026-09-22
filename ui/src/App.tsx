/**
 * Root admin UI component.
 *
 * Orchestrates the overall layout, wires together all hooks
 * (`useUiEvents`, `useSnapshotFeed`, `useWizard`, `useSessions`,
 * `useConnectLookup`, `useTools`, `useCollapsedSections`, …), and delegates
 * rendering to dedicated components in `./components/` — the 36px `Header`,
 * the resizable left tool column (`LeftToolPane`) and the right
 * preview/diagnostics column (`RightPane`).
 *
 * The component is intentionally thin — all UI sections are rendered by
 * single-purpose components, and all stateful logic lives in hooks.
 */

import { ConfigProvider } from 'antd';
import { useCallback, useEffect, useMemo, useState } from 'react';
import { Group, Panel, Separator, usePanelRef } from 'react-resizable-panels';
import appLogo from '../../assets/icons/android-ui-mcp-server-64.png';
import { ErrorBoundary } from './components/ErrorBoundary.js';
import { Header } from './components/Header.js';
import { LeftToolPane } from './components/LeftToolPane.js';
import { RightPane } from './components/RightPane.js';
import { useCollapsedSections } from './hooks/useCollapsedSections.js';
import { useConnectLookup } from './hooks/useConnectLookup.js';
import { useConsole } from './hooks/useConsole.js';
import { useElapsedSeconds } from './hooks/useElapsedSeconds.js';
import { useEmulators } from './hooks/useEmulators.js';
import { useErrorToast } from './hooks/useErrorToast.js';
import { useLogBuffer } from './hooks/useLogBuffer.js';
import { useReadme } from './hooks/useReadme.js';
import { useSessions } from './hooks/useSessions.js';
import { useSnapshotFeed } from './hooks/useSnapshotFeed.js';
import { useUiEvents } from './hooks/useUiEvents.js';
import { useToolProgressScroll } from './hooks/useToolProgressScroll.js';
import { useTools } from './hooks/useTools.js';
import { useWizard } from './hooks/useWizard.js';
import {
  detectLocale,
  LOCALE_OPTIONS,
  type Locale,
  UI_STRINGS,
} from './i18n/index.js';
import { nativeClient } from './nativeClient.js';
import { DARK_THEME, LIGHT_THEME } from './theme.js';
import type { AdbRuntime, Snapshot, ThemeMode } from './types.js';
import { EMPTY_SNAPSHOT } from './types.js';
import { copyTextToClipboard } from './utils/clipboard.js';
import { formatTemplate } from './utils/formatHelpers.js';
import { parseLogs, translateUiLogMessage } from './utils/logHelpers.js';
import { getChannelDisplay, getPhaseDisplay, getStatusLevelDisplay } from './utils/phaseHelpers.js';
import { buildLivePreviewDevices } from './utils/livePreviewDevices.js';

const ADB_VERSION_RE = /(\d+\.\d+\.\d+)/;
const USB_ATTEMPT_STATUS_RE = /(?:Próba USB|USB attempt) #(\d+)/i;
const USB_ATTEMPT_LOG_RE = /(?:Próba USB|USB retry|USB attempt) #(\d+)/i;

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
  const [nowMs, setNowMs] = useState(() => Date.now());

  // ── UI state ───────────────────────────────────────────────────────────
  const [activeLocale, setActiveLocale] = useState('pl');
  const [themeMode, setThemeMode] = useState<ThemeMode>('dark');
  // Left tool pane collapse — driven by the topbar toggle and synced back
  // when the user drags the pane separator to zero width.
  const leftPaneRef = usePanelRef();
  const [leftPaneCollapsed, setLeftPaneCollapsed] = useState(false);

  const onToggleLeftPane = useCallback(() => {
    const pane = leftPaneRef.current;
    if (!pane) return;
    if (pane.isCollapsed()) pane.expand();
    else pane.collapse();
  }, [leftPaneRef]);

  const onLeftPaneResize = useCallback(() => {
    setLeftPaneCollapsed(leftPaneRef.current?.isCollapsed() ?? false);
  }, [leftPaneRef]);

  // ── Live Preview (scrcpy) ──────────────────────────────────────────────
  const [selectedLivePreviewSerial, setSelectedLivePreviewSerial] = useState<string | null>(null);
  // When true, the LivePreviewSection will auto-start the preview as soon as
  // `selectedLivePreviewSerial` changes. Set by `onPreviewDevice` (the
  // "preview" action in the Emulators section) so clicking preview there both
  // selects the device and starts streaming immediately.
  const [livePreviewAutoStart, setLivePreviewAutoStart] = useState(false);

  // ── i18n ───────────────────────────────────────────────────────────────
  const detectTheme = (): ThemeMode =>
    window.matchMedia?.('(prefers-color-scheme: dark)').matches ? 'dark' : 'light';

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
  // ── Error toast system ─────────────────────────────────────────────────
  const { showError, showSuccess, showInfo } = useErrorToast();

  // ── Frontend console log buffer ────────────────────────────────────────
  const { mergeFrontendLogs, clearFrontendLogs } = useLogBuffer(setSnapshot);

  // ── Native UI event channel ──────────────────────────────────────────
  const { channelState, eventBusRef, transportRef } = useUiEvents(
    (next) =>
      setSnapshot({
        ...next,
        logs: mergeFrontendLogs(next.logs || []),
      }),
    (line) =>
      setSnapshot((prev) => ({
        ...prev,
        logs: [...prev.logs, line].slice(-1000),
      })),
    (msg) => {
      showError(`${t('channelError')}: ${msg}`, msg, { t });
    },
  );

  // ── Emulators (native event bus) ─────────────────────────────────────
  const emulators = useEmulators(eventBusRef);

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
  const wizardLocked = snapshot.activeSessions.some((session) => session.online !== false);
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

  // ── Snapshot data sources (bootstrap, polling, ADB runtime events) ────
  const { bootstrapData } = useSnapshotFeed({
    t,
    setSnapshot,
    mergeFrontendLogs,
    setQrImage,
    setServiceName,
    setAdbRuntime,
    channelState,
    eventBusRef,
    phase: snapshot.phase,
    pairingMethod: snapshot.pairingMethod,
    showError,
  });

  // ── Tick for countdown timers ──────────────────────────────────────────
  useEffect(() => {
    const interval = setInterval(() => setNowMs(Date.now()), 250);
    return () => clearInterval(interval);
  }, []);

  // ── Transport ref sync ─────────────────────────────────────────────────
  useEffect(() => {
    transportRef.current = snapshot.transport;
  }, [snapshot.transport, transportRef]);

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
    return [...base].toSorted((a, b) => {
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
      await nativeClient.command('control.log.clear', {});
    } catch {
      // best-effort
    }
    clearFrontendLogs();
    setSnapshot((prev) => ({ ...prev, logs: [] }));
  }, [clearFrontendLogs]);

  // ── Copy log handler ───────────────────────────────────────────────────
  const onCopyLog = useCallback(() => {
    copyTextToClipboard(snapshot.logs.join('\n'));
  }, [snapshot.logs]);

  // ── Derived display values ─────────────────────────────────────────────
  const antdTheme = themeMode === 'light' ? LIGHT_THEME : DARK_THEME;
  const elapsedSec = useElapsedSeconds(snapshot.elapsedMs);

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

  // ── Display strings ────────────────────────────────────────────────────
  const channelDisplay = getChannelDisplay(channelState, snapshot.transport, t);
  const statusLevelDisplay = getStatusLevelDisplay(snapshot.statusLevel, t);
  const phaseDisplay = getPhaseDisplay(snapshot.phase, t);

  // ── Init locale & theme on mount ───────────────────────────────────────
  // oxlint-disable-next-line react-hooks/exhaustive-deps
  useEffect(() => {
    setActiveLocale(detectLocale());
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

  const onCloseToTray = useCallback(async () => {
    console.debug('[App] onCloseToTray: hiding window to tray');
    try {
      const { getCurrentWindow } = await import('@tauri-apps/api/window');
      await getCurrentWindow().hide();
    } catch (error) {
      console.error('[App] onCloseToTray: Tauri hide failed:', error);
      // Non-Tauri environment (e.g. browser dev) — fallback to minimize
      try {
        window.close();
      } catch {
        /* no-op */
      }
    }
  }, []);

  const onPreviewDevice = useCallback(
    (serial: string) => {
      console.debug(`[App] onPreviewDevice: serial=${serial}`);
      setSelectedLivePreviewSerial(serial);
      setLivePreviewAutoStart(true);
      expandSection('livePreview');
    },
    [expandSection],
  );

  const onAutoStartConsumed = useCallback(() => setLivePreviewAutoStart(false), []);

  // ── Emulator connect from wizard ───────────────────────────────────────
  const [emulatorConnectInFlight, setEmulatorConnectInFlight] = useState(false);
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
        await emulators.refresh();
      } catch (error) {
        console.error(`[App] onConnectEmulator: failed for '${avdName}':`, error);
        showError(t('emulatorsActionError'), error, { t });
      } finally {
        setEmulatorConnectInFlight(false);
      }
    },
    [emulators, showInfo, showError, t],
  );

  const connectDiscovery = useMemo(
    () => ({
      hasSuggestedConnectAddress,
      isConnectDiscoveryStep,
      showConnectStep,
      showConnectDiscoveryLoading,
      showConnectDiscoveryWarning,
      connectLookupInfoVisible,
      connectLookupInfoFadingOut,
    }),
    [
      hasSuggestedConnectAddress,
      isConnectDiscoveryStep,
      showConnectStep,
      showConnectDiscoveryLoading,
      showConnectDiscoveryWarning,
      connectLookupInfoVisible,
      connectLookupInfoFadingOut,
    ],
  );

  return (
    <ErrorBoundary>
      <ConfigProvider theme={antdTheme}>
        <div className="app-root">
          <Header
            t={t}
            activeLocale={activeLocale}
            setActiveLocale={setActiveLocale}
            themeMode={themeMode}
            setThemeMode={setThemeMode}
            localeOptions={LOCALE_OPTIONS}
            shuttingDown={shuttingDown}
            onShutdownServer={onShutdownServer}
            onCloseToTray={onCloseToTray}
            appLogo={appLogo}
            channelState={channelState}
            channelDisplay={channelDisplay}
            leftPaneCollapsed={leftPaneCollapsed}
            onToggleLeftPane={onToggleLeftPane}
          />

          <div className="app-body">
            <Group orientation="horizontal" className="pane-group">
              {/* Left tool column — sessions, emulators, wizard, tools, setup. */}
              <Panel
                className="pane-left"
                panelRef={leftPaneRef}
                collapsible
                collapsedSize={0}
                defaultSize={340}
                minSize={280}
                maxSize={560}
                onResize={onLeftPaneResize}
              >
                <LeftToolPane
                  t={t}
                  snapshot={snapshot}
                  collapsed={collapsedSections}
                  toggleSection={toggleSection}
                  sessions={sessions}
                  emulators={emulators}
                  wizard={wizard}
                  tools={tools}
                  readme={readme}
                  mergedTools={mergedTools}
                  wizardAvds={wizardAvds}
                  adbRuntime={adbRuntime}
                  adbWidgetTitle={adbWidgetTitle}
                  adbWidgetText={adbWidgetText}
                  qrImage={qrImage}
                  serviceName={serviceName}
                  nowMs={nowMs}
                  hasWifiSession={hasWifiSession}
                  wizardLocked={wizardLocked}
                  pairingMethodSelectionDisabled={pairingMethodSelectionDisabled}
                  connectDiscovery={connectDiscovery}
                  usbRetryBadgeText={usbRetryBadgeText}
                  usbAttemptNumber={usbAttemptNumber}
                  toolProgressAutoScroll={toolProgressAutoScroll}
                  setToolProgressAutoScroll={setToolProgressAutoScroll}
                  toolProgressSimpleBarRef={toolProgressSimpleBarRef}
                  onToolProgressScroll={onToolProgressScroll}
                  scrollToolProgressToBottom={scrollToolProgressToBottom}
                  showError={showError}
                  showSuccess={showSuccess}
                  showInfo={showInfo}
                  onPreviewDevice={onPreviewDevice}
                  onConnectEmulator={onConnectEmulator}
                  emulatorConnectInFlight={emulatorConnectInFlight}
                  eventBusRef={eventBusRef}
                  appVersion={bootstrapData?.appVersion}
                />
              </Panel>

              <Separator className="pane-separator" />

              {/* Right column — Running Devices over Logcat. */}
              <RightPane
                t={t}
                themeMode={themeMode}
                collapsed={collapsedSections}
                toggleSection={toggleSection}
                devices={livePreviewDevices}
                selectedSerial={selectedLivePreviewSerial}
                setSelectedSerial={setSelectedLivePreviewSerial}
                autoStart={livePreviewAutoStart}
                onAutoStartConsumed={onAutoStartConsumed}
                channelDisplay={channelDisplay}
                channelState={channelState}
                statusLevelDisplay={statusLevelDisplay}
                statusLevel={snapshot.statusLevel}
                phaseDisplay={phaseDisplay}
                phase={snapshot.phase}
                elapsedSec={elapsedSec}
                localizedStatusMessage={localizedStatusMessage}
                parsedLogs={parsedLogs}
                autoScrollEnabled={autoScrollEnabled}
                setAutoScrollEnabled={setAutoScrollEnabled}
                onClearLog={onClearLog}
                onCopyLog={onCopyLog}
                isFinished={isFinished}
                wizardLocked={wizardLocked}
                hasTrackedSessions={hasTrackedSessions}
                showError={showError}
              />
            </Group>
          </div>
        </div>
      </ConfigProvider>
    </ErrorBoundary>
  );
}
