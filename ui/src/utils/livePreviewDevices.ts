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
    if (!session.serial || seen.has(session.serial)) continue;
    const avdName = avdNameBySerial.get(session.serial);
    // Offline sessions stay hidden — EXCEPT a running AVD adb hasn't
    // brought online yet: its serial must remain selectable so an open
    // preview tab shows the boot overlay instead of being pruned.
    if (session.online === false && avdName == null) continue;
    seen.add(session.serial);
    const name = avdName ?? session.label;
    devices.push({ serial: session.serial, label: `${name} (${session.serial})` });
  }
  // Running emulators adb hasn't registered at all yet — surface them so a
  // preview can open during early boot and show the startup overlay.
  for (const avd of avds ?? []) {
    if (!avd.running || !avd.serial || seen.has(avd.serial)) continue;
    seen.add(avd.serial);
    devices.push({ serial: avd.serial, label: `${avd.name} (${avd.serial})` });
  }
  return devices;
}
