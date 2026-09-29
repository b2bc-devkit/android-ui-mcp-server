/**
 * `LeftToolPane` — the left tool column of the docked layout.
 *
 * Hosts Sessions, WiFi Quick Connect, Emulators, Wizard, Agents, Tools,
 * Tool Progress, Setup and About sections inside the resizable left pane.
 * All state/logic lives in App-level hooks; this component only wires props.
 */

import { Skeleton } from 'antd';
import type React from 'react';
import { lazy, Suspense, useCallback } from 'react';
import type SimpleBarCore from 'simplebar-core';
import type { useEmulators } from '../hooks/useEmulators.js';
import type { useReadme } from '../hooks/useReadme.js';
import type { useSessions } from '../hooks/useSessions.js';
import type { useTools } from '../hooks/useTools.js';
import type { useUiEvents } from '../hooks/useUiEvents.js';
import type { useWizard } from '../hooks/useWizard.js';
import type { AdbRuntime, ActiveTool, Snapshot } from '../types.js';
import { AgentsList } from './AgentsList.js';
import { EmulatorsSection } from './EmulatorsSection.js';
import { SessionsList } from './SessionsList.js';
import { SetupSection } from './SetupSection.js';
import { ToolProgress } from './ToolProgress.js';
import { ToolsList } from './ToolsList.js';
import { WifiQuickConnectSection } from './WifiQuickConnectSection.js';
import { Wizard, type WizardAvd } from './Wizard.js';

// The About section renders the README through react-markdown + remark-gfm —
// lazy-load it so neither it nor the Markdown stack is in the initial bundle.
const AboutSection = lazy(() =>
  import('./AboutSection.js').then((m) => ({ default: m.AboutSection })),
);

const ABOUT_SKELETON_PARAGRAPH = { rows: 2 };

type SessionsHook = ReturnType<typeof useSessions>;
type EmulatorsHook = ReturnType<typeof useEmulators>;
type WizardHook = ReturnType<typeof useWizard>;
type ToolsHook = ReturnType<typeof useTools>;
type ReadmeHook = ReturnType<typeof useReadme>;
type EventBusRef = ReturnType<typeof useUiEvents>['eventBusRef'];
type Translate = (key: string) => string;
type ToastFn = (
  title: string,
  details?: string | Error | unknown,
  options?: { t?: (key: string) => string },
) => void;

/** Connect-step discovery flags derived in `App`. */
export interface ConnectDiscoveryFlags {
  hasSuggestedConnectAddress: boolean;
  isConnectDiscoveryStep: boolean;
  showConnectStep: boolean;
  showConnectDiscoveryLoading: boolean;
  showConnectDiscoveryWarning: boolean;
  connectLookupInfoVisible: boolean;
  connectLookupInfoFadingOut: boolean;
}

/** Props for the {@link LeftToolPane} component. */
export interface LeftToolPaneProps {
  t: Translate;
  snapshot: Snapshot;
  /** Per-section collapsed state keyed by section id. */
  collapsed: Record<string, boolean>;
  /** Toggle a single section by id. */
  toggleSection: (key: string) => void;
  sessions: SessionsHook;
  emulators: EmulatorsHook;
  wizard: WizardHook;
  tools: ToolsHook;
  readme: ReadmeHook;
  /** Catalogue merged with realtime tool activity. */
  mergedTools: ActiveTool[];
  /** AVDs in the simplified shape the wizard needs. */
  wizardAvds: WizardAvd[];
  adbRuntime: AdbRuntime | null;
  adbWidgetTitle: string;
  adbWidgetText: string;
  qrImage: string;
  serviceName: string;
  hasWifiSession: boolean;
  wizardLocked: boolean;
  pairingMethodSelectionDisabled: boolean;
  connectDiscovery: ConnectDiscoveryFlags;
  usbRetryBadgeText: string;
  usbAttemptNumber: number;
  toolProgressAutoScroll: boolean;
  setToolProgressAutoScroll: React.Dispatch<React.SetStateAction<boolean>>;
  toolProgressSimpleBarRef: React.RefObject<SimpleBarCore | null>;
  onToolProgressScroll: (event: Event) => void;
  scrollToolProgressToBottom: () => void;
  showError: ToastFn;
  showSuccess: (title: string) => void;
  showInfo: (title: string) => void;
  onPreviewDevice: (serial: string) => void;
  onConnectEmulator: (avdName: string) => Promise<void>;
  emulatorConnectInFlight: boolean;
  eventBusRef: EventBusRef;
  /** App version shown in the About section. */
  appVersion?: string;
}

/**
 * Renders the left tool column.
 *
 * @param props - The {@link LeftToolPaneProps} for the component.
 * @returns The pane content element.
 */
export function LeftToolPane({
  t,
  snapshot,
  collapsed,
  toggleSection,
  sessions,
  emulators,
  wizard,
  tools,
  readme,
  mergedTools,
  wizardAvds,
  adbRuntime,
  adbWidgetTitle,
  adbWidgetText,
  qrImage,
  serviceName,
  hasWifiSession,
  wizardLocked,
  pairingMethodSelectionDisabled,
  connectDiscovery,
  usbRetryBadgeText,
  usbAttemptNumber,
  toolProgressAutoScroll,
  setToolProgressAutoScroll,
  toolProgressSimpleBarRef,
  onToolProgressScroll,
  scrollToolProgressToBottom,
  showError,
  showSuccess,
  showInfo,
  onPreviewDevice,
  onConnectEmulator,
  emulatorConnectInFlight,
  eventBusRef,
  appVersion,
}: LeftToolPaneProps): React.ReactElement {
  const onToggleSessions = useCallback(() => toggleSection('sessions'), [toggleSection]);
  const onToggleWifiQuickConnect = useCallback(
    () => toggleSection('wifiQuickConnect'),
    [toggleSection],
  );
  const onToggleEmulators = useCallback(() => toggleSection('emulators'), [toggleSection]);
  const onToggleWizard = useCallback(() => toggleSection('wizard'), [toggleSection]);
  const onToggleAgents = useCallback(() => toggleSection('agents'), [toggleSection]);
  const onToggleTools = useCallback(() => toggleSection('tools'), [toggleSection]);
  const onToggleToolProgress = useCallback(
    () => toggleSection('toolProgress'),
    [toggleSection],
  );
  const onToggleSetup = useCallback(() => toggleSection('setup'), [toggleSection]);
  const onToggleAbout = useCallback(() => toggleSection('about'), [toggleSection]);

  return (
    <div className="pane-left-scroll">
      <SessionsList
        t={t}
        activeSessions={snapshot.activeSessions}
        sessionActionInFlight={sessions.sessionActionInFlight}
        onDisconnectSession={sessions.onDisconnectSession}
        onReconnectSession={sessions.onReconnectSession}
        onKillSession={sessions.onKillSession}
        onKillAndNoReconnectSession={sessions.onKillAndNoReconnectSession}
        collapsed={!!collapsed.sessions}
        onToggleCollapse={onToggleSessions}
        adbRuntime={adbRuntime}
        adbWidgetTitle={adbWidgetTitle}
        adbWidgetText={adbWidgetText}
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
          collapsed={!!collapsed.wifiQuickConnect}
          onToggleCollapse={onToggleWifiQuickConnect}
        />
      )}

      <EmulatorsSection
        t={t}
        collapsed={!!collapsed.emulators}
        onToggleCollapse={onToggleEmulators}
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

      <Wizard
        t={t}
        snapshot={snapshot}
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
        showConnectStep={connectDiscovery.showConnectStep}
        hasSuggestedConnectAddress={connectDiscovery.hasSuggestedConnectAddress}
        isConnectDiscoveryStep={connectDiscovery.isConnectDiscoveryStep}
        showConnectDiscoveryLoading={connectDiscovery.showConnectDiscoveryLoading}
        showConnectDiscoveryWarning={connectDiscovery.showConnectDiscoveryWarning}
        connectLookupInfoVisible={connectDiscovery.connectLookupInfoVisible}
        connectLookupInfoFadingOut={connectDiscovery.connectLookupInfoFadingOut}
        usbRetryBadgeText={usbRetryBadgeText}
        usbAttemptNumber={usbAttemptNumber}
        avds={wizardAvds}
        onConnectEmulator={onConnectEmulator}
        emulatorConnectInFlight={emulatorConnectInFlight}
        collapsed={!!collapsed.wizard}
        onToggleCollapse={onToggleWizard}
      />

      <AgentsList
        t={t}
        aiAgents={snapshot.aiAgents}
        collapsed={!!collapsed.agents}
        onToggleCollapse={onToggleAgents}
        onDisconnectAgent={sessions.onDisconnectAgent}
        sessionActionInFlight={sessions.sessionActionInFlight}
      />

      <ToolsList
        t={t}
        activeTools={mergedTools}
        expandedToolKeys={tools.expandedToolKeys}
        setExpandedToolKeys={tools.setExpandedToolKeys}
        toolMdCache={tools.toolMdCache}
        collapsed={!!collapsed.tools}
        onToggleCollapse={onToggleTools}
      />

      <ToolProgress
        t={t}
        toolProgress={snapshot.toolProgress}
        expandedCollapsedToolKeys={tools.expandedCollapsedToolKeys}
        setExpandedCollapsedToolKeys={tools.setExpandedCollapsedToolKeys}
        autoScrollEnabled={toolProgressAutoScroll}
        setAutoScrollEnabled={setToolProgressAutoScroll}
        toolProgressSimpleBarRef={toolProgressSimpleBarRef}
        onToolProgressScroll={onToolProgressScroll}
        scrollToolProgressToBottom={scrollToolProgressToBottom}
        collapsed={!!collapsed.toolProgress}
        onToggleCollapse={onToggleToolProgress}
      />

      <SetupSection
        t={t}
        collapsed={!!collapsed.setup}
        onToggleCollapse={onToggleSetup}
      />

      <Suspense
        fallback={
          <Skeleton
            active
            className="stacked-section about-section-fallback"
            paragraph={ABOUT_SKELETON_PARAGRAPH}
          />
        }
      >
        <AboutSection
          t={t}
          readme={readme}
          collapsed={!!collapsed.about}
          onToggleCollapse={onToggleAbout}
          appVersion={appVersion}
        />
      </Suspense>
    </div>
  );
}
