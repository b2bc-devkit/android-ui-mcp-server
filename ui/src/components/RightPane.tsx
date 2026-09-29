/**
 * `RightPane` — the right column of the docked layout: the "Running Devices"
 * live preview on top of the Diagnostics (logcat) pane, separated by a
 * draggable `Separator`.
 */

import { Flex, Spin } from 'antd';
import type React from 'react';
import { lazy, Suspense, useCallback } from 'react';
import { Group, Panel, Separator } from 'react-resizable-panels';
import type { ParsedLogEntry, SetupStatusLevel } from '../types.js';
import type { LivePreviewDevice } from '../utils/livePreviewDevices.js';
import type { ThemeMode } from '../types.js';
import { Diagnostics } from './Diagnostics.js';

// The live preview section pulls in @yume-chan/scrcpy-decoder-webcodecs —
// lazy-load it so the decoder stays out of the initial bundle.
const LivePreviewSection = lazy(() =>
  import('./LivePreviewSection.js').then((m) => ({
    default: m.LivePreviewSection,
  })),
);

type Translate = (key: string) => string;

/** Props for the {@link RightPane} component. */
export interface RightPaneProps {
  t: Translate;
  themeMode: ThemeMode;
  /** Per-section collapsed state keyed by section id. */
  collapsed: Record<string, boolean>;
  /** Toggle a single section by id. */
  toggleSection: (key: string) => void;
  devices: LivePreviewDevice[];
  selectedSerial: string | null;
  setSelectedSerial: (serial: string | null) => void;
  autoStart: boolean;
  onAutoStartConsumed: () => void;
  channelDisplay: string;
  channelState: string;
  statusLevelDisplay: string;
  statusLevel: SetupStatusLevel;
  phaseDisplay: string;
  phase: string;
  /** Server-reported elapsed setup time (ms); ticked locally by the status bar. */
  elapsedMs: number;
  localizedStatusMessage: string;
  parsedLogs: ParsedLogEntry[];
  autoScrollEnabled: boolean;
  setAutoScrollEnabled: React.Dispatch<React.SetStateAction<boolean>>;
  onClearLog: () => void;
  onCopyLog: () => void;
  isFinished: boolean;
  wizardLocked: boolean;
  hasTrackedSessions: boolean;
  showError: (
    title: string,
    details?: string | Error | unknown,
    options?: { t?: (key: string) => string },
  ) => void;
}

/**
 * Renders the live preview + diagnostics column.
 *
 * @param props - The {@link RightPaneProps} for the component.
 * @returns The right pane element.
 */
export function RightPane({
  t,
  themeMode,
  collapsed,
  toggleSection,
  devices,
  selectedSerial,
  setSelectedSerial,
  autoStart,
  onAutoStartConsumed,
  channelDisplay,
  channelState,
  statusLevelDisplay,
  statusLevel,
  phaseDisplay,
  phase,
  elapsedMs,
  localizedStatusMessage,
  parsedLogs,
  autoScrollEnabled,
  setAutoScrollEnabled,
  onClearLog,
  onCopyLog,
  isFinished,
  wizardLocked,
  hasTrackedSessions,
  showError,
}: RightPaneProps): React.ReactElement {
  const onToggleLivePreview = useCallback(
    () => toggleSection('livePreview'),
    [toggleSection],
  );
  const onToggleDiagnostics = useCallback(
    () => toggleSection('diagnostics'),
    [toggleSection],
  );

  return (
    <Panel className="pane-right" minSize="30%">
      <Group orientation="vertical" className="pane-group">
        <Panel className="pane-preview" minSize="25%" defaultSize="60%">
          <Suspense
            fallback={
              <Flex className="live-preview-fallback" align="center" justify="center">
                <Spin />
              </Flex>
            }
          >
            <LivePreviewSection
              t={t}
              collapsed={!!collapsed.livePreview}
              onToggleCollapse={onToggleLivePreview}
              devices={devices}
              selectedSerial={selectedSerial}
              setSelectedSerial={setSelectedSerial}
              showError={showError}
              autoStart={autoStart}
              onAutoStartConsumed={onAutoStartConsumed}
            />
          </Suspense>
        </Panel>

        <Separator className="pane-separator" />

        <Panel className="pane-diagnostics" minSize="15%" defaultSize="40%">
          <Diagnostics
            themeMode={themeMode}
            t={t}
            channelDisplay={channelDisplay}
            channelState={channelState}
            statusLevelDisplay={statusLevelDisplay}
            statusLevel={statusLevel}
            phaseDisplay={phaseDisplay}
            phase={phase}
            elapsedMs={elapsedMs}
            localizedStatusMessage={localizedStatusMessage}
            parsedLogs={parsedLogs}
            autoScrollEnabled={autoScrollEnabled}
            setAutoScrollEnabled={setAutoScrollEnabled}
            onClearLog={onClearLog}
            onCopyLog={onCopyLog}
            isFinished={isFinished}
            wizardLocked={wizardLocked}
            hasTrackedSessions={hasTrackedSessions}
            collapsed={!!collapsed.diagnostics}
            onToggleCollapse={onToggleDiagnostics}
          />
        </Panel>
      </Group>
    </Panel>
  );
}
