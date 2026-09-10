import type { ActiveSession } from '../types.js';

/** A device entry offered in the Live Preview device selector. */
export interface LivePreviewDevice {
  serial: string;
  label: string;
}

/**
 * Builds the Live Preview device list from active ADB sessions, deduplicated by
 * serial. Kept in a standalone module so `App.tsx` can use it without
 * statically importing `LivePreviewSection` (which would defeat the
 * lazy-loading of the scrcpy/WebCodecs decoder).
 */
export function buildLivePreviewDevices(activeSessions: ActiveSession[]): LivePreviewDevice[] {
  const seen = new Set<string>();
  const devices: LivePreviewDevice[] = [];
  for (const session of activeSessions) {
    if (!session.serial || session.online === false || seen.has(session.serial)) continue;
    seen.add(session.serial);
    devices.push({ serial: session.serial, label: `${session.label} (${session.serial})` });
  }
  return devices;
}
