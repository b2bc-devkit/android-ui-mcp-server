/**
 * Helpers for presenting per-device scrcpy (Live Preview) session status.
 */

import type { ActiveSession, ScrcpySessionStatus } from '../types.js';

/** Visual tone of the aggregate widget. */
export type ScrcpyTone = 'ok' | 'idle';

/** A device eligible for a scrcpy session (online, with a serial). */
export interface ScrcpyDevice {
  id: string;
  serial?: string;
  label: string;
  /** Present when a live-preview session is streaming on the device. */
  status?: ScrcpySessionStatus;
}

/**
 * Devices tracked for the widget.
 *
 * @param sessions - Active sessions from the snapshot.
 * @returns Devices with their scrcpy session status (if any).
 */
export function scrcpyDevices(sessions: readonly ActiveSession[]): ScrcpyDevice[] {
  return sessions
    .filter((s) => Boolean(s.serial) && s.online !== false && s.disconnectedManually !== true)
    .map((s) => ({
      id: s.id,
      serial: s.serial ?? s.id,
      label: s.model ? `${s.model} (${s.serial})` : (s.serial ?? s.id),
      status: s.scrcpy,
    }));
}

/**
 * Aggregate tone: `ok` when at least one device streams, `idle` otherwise.
 *
 * @param devices - Devices from {@link scrcpyDevices}.
 * @returns The widget tone.
 */
export function aggregateScrcpyTone(devices: readonly ScrcpyDevice[]): ScrcpyTone {
  return devices.some((d) => d.status != null) ? 'ok' : 'idle';
}

/**
 * One-line summary for the session detail view.
 *
 * @param status - Scrcpy session status.
 * @returns The summary text.
 */
export function formatScrcpyStatus(status: ScrcpySessionStatus): string {
  return [`${status.width}x${status.height}`, `v${status.version}`].join(' • ');
}
