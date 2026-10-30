import type { ActiveSession, EmulatorAvd } from '../types.js';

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
 *
 * When `avds` is provided, a session whose serial maps to a running AVD is
 * labelled with the AVD name (what the Emulators section shows) instead of
 * the generic device model (`sdk_gphone64_x86_64`), which is identical
 * across every emulator.
 */
export function buildLivePreviewDevices(
  activeSessions: ActiveSession[],
  avds?: EmulatorAvd[],
): LivePreviewDevice[] {
  const avdNameBySerial = new Map<string, string>();
  for (const avd of avds ?? []) {
    if (avd.running && avd.serial) avdNameBySerial.set(avd.serial, avd.name);
  }
  const seen = new Set<string>();
  const devices: LivePreviewDevice[] = [];
  for (const session of activeSessions) {
    if (!session.serial || session.online === false || seen.has(session.serial)) continue;
    seen.add(session.serial);
    const name = avdNameBySerial.get(session.serial) ?? session.label;
    devices.push({ serial: session.serial, label: `${name} (${session.serial})` });
  }
  return devices;
}
