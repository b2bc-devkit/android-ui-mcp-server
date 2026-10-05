/**
 * Helpers for presenting the persistent UiAutomator2 server status.
 */

import type { ActiveSession, UiAutomatorState, UiAutomatorStatus } from '../types.js';

const STATE_KEYS: Record<UiAutomatorState, string> = {
  stopped: 'uiAutomatorStateStopped',
  installing: 'uiAutomatorStateInstalling',
  starting: 'uiAutomatorStateStarting',
  running: 'uiAutomatorStateRunning',
  error: 'uiAutomatorStateError',
  disabled: 'uiAutomatorStateDisabled',
};

/** Visual tone of the aggregate widget. */
export type UiAutomatorTone = 'ok' | 'busy' | 'error' | 'idle';

/**
 * Localized label for a server state.
 *
 * @param t - Translation function.
 * @param state - Server state.
 * @returns The localized label.
 */
export const uiAutomatorStateLabel = (t: (key: string) => string, state: UiAutomatorState): string =>
  t(STATE_KEYS[state] ?? STATE_KEYS.stopped);

/**
 * One-line summary: state, local port and error message when present.
 *
 * @param t - Translation function.
 * @param status - Server status.
 * @returns The summary text.
 */
export function formatUiAutomatorStatus(
  t: (key: string) => string,
  status: UiAutomatorStatus,
): string {
  const parts = [uiAutomatorStateLabel(t, status.state)];
  if (status.version) parts.push(`v${status.version}`);
  if (status.localPort != null) parts.push(`127.0.0.1:${status.localPort}`);
  if (status.message) parts.push(status.message);
  return parts.join(' • ');
}

/** A device eligible for a UiAutomator2 server (online, with a serial). */
export interface UiAutomatorDevice {
  id: string;
  /** ADB serial used to address the device (restart target). */
  serial?: string;
  label: string;
  status: UiAutomatorStatus;
}

/**
 * Devices tracked for the widget; untracked online devices count as stopped.
 *
 * @param sessions - Active sessions from the snapshot.
 * @returns Devices with their server status.
 */
export function uiAutomatorDevices(sessions: readonly ActiveSession[]): UiAutomatorDevice[] {
  return sessions
    .filter((s) => Boolean(s.serial) && s.online !== false && s.disconnectedManually !== true)
    .map((s) => ({
      id: s.id,
      serial: s.serial ?? s.id,
      label: s.model ? `${s.model} (${s.serial})` : (s.serial ?? s.id),
      status: s.uiAutomator ?? { state: 'stopped' },
    }));
}

/**
 * Aggregate tone: any error → error, any install/start → busy, all running →
 * ok, otherwise idle (no devices, disabled or stopped).
 *
 * @param devices - Devices from {@link uiAutomatorDevices}.
 * @returns The widget tone.
 */
export function aggregateUiAutomatorTone(devices: readonly UiAutomatorDevice[]): UiAutomatorTone {
  if (devices.length === 0) return 'idle';
  const states = devices.map((d) => d.status.state);
  if (states.includes('error')) return 'error';
  if (states.includes('installing') || states.includes('starting')) return 'busy';
  if (states.every((s) => s === 'running')) return 'ok';
  return 'idle';
}
