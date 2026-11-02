import { describe, expect, it } from 'vitest';
import type { ActiveSession, EmulatorAvd } from '../types.js';
import { buildLivePreviewDevices } from './livePreviewDevices.js';

function makeSession(overrides: Partial<ActiveSession> = {}): ActiveSession {
  return {
    id: 'emulator-5554',
    transport: 'emulator',
    state: 'connected',
    source: 'detected',
    label: 'sdk_gphone64_x86_64',
    serial: 'emulator-5554',
    online: true,
    ...overrides,
  };
}

function makeAvd(overrides: Partial<EmulatorAvd> = {}): EmulatorAvd {
  return {
    name: 'mcp_test_avd',
    path: null,
    target: null,
    based: null,
    tagAbi: null,
    running: true,
    serial: 'emulator-5554',
    ...overrides,
  };
}

describe('livePreviewDevices.buildLivePreviewDevices', () => {
  it('labels sessions with model + serial when no AVDs are provided', () => {
    const devices = buildLivePreviewDevices([makeSession()]);
    expect(devices).toEqual([
      { serial: 'emulator-5554', label: 'sdk_gphone64_x86_64 (emulator-5554)' },
    ]);
  });

  it('labels emulator sessions with the AVD name from the emulators list', () => {
    const devices = buildLivePreviewDevices(
      [
        makeSession(),
        makeSession({ id: 'emulator-5556', serial: 'emulator-5556' }),
        makeSession({ id: 'phone-usb', serial: 'phone-usb', label: 'Pixel 7', transport: 'usb' }),
      ],
      [
        makeAvd({ name: 'Medium_Phone_API_36.1', serial: 'emulator-5554' }),
        makeAvd({ name: 'mcp_test_avd', serial: 'emulator-5556' }),
      ],
    );
    expect(devices).toEqual([
      { serial: 'emulator-5554', label: 'Medium_Phone_API_36.1 (emulator-5554)' },
      { serial: 'emulator-5556', label: 'mcp_test_avd (emulator-5556)' },
      { serial: 'phone-usb', label: 'Pixel 7 (phone-usb)' },
    ]);
  });

  it('ignores AVDs that are not running or have no serial', () => {
    const devices = buildLivePreviewDevices(
      [makeSession()],
      [
        makeAvd({ running: false, serial: null }),
        makeAvd({ name: 'stopped_avd', running: false, serial: 'emulator-9998' }),
      ],
    );
    expect(devices).toEqual([
      { serial: 'emulator-5554', label: 'sdk_gphone64_x86_64 (emulator-5554)' },
    ]);
  });

  it('offers a running AVD adb has not registered yet (early boot)', () => {
    const devices = buildLivePreviewDevices(
      [makeSession()],
      [makeAvd({ name: 'booting_avd', serial: 'emulator-9999' })],
    );
    expect(devices).toEqual([
      { serial: 'emulator-5554', label: 'sdk_gphone64_x86_64 (emulator-5554)' },
      { serial: 'emulator-9999', label: 'booting_avd (emulator-9999)' },
    ]);
  });

  it('keeps an offline session whose AVD is running (mid-boot)', () => {
    const devices = buildLivePreviewDevices(
      [makeSession({ online: false })],
      [makeAvd({ name: 'booting_avd' })],
    );
    expect(devices).toEqual([
      { serial: 'emulator-5554', label: 'booting_avd (emulator-5554)' },
    ]);
  });

  it('skips offline sessions and dedupes by serial', () => {
    const devices = buildLivePreviewDevices([
      makeSession(),
      makeSession({ online: false }),
      makeSession({ label: 'duplicate' }),
    ]);
    expect(devices).toHaveLength(1);
  });

  it('skips an offline session with no running AVD (unplugged/physical)', () => {
    const devices = buildLivePreviewDevices([
      makeSession(),
      makeSession({ id: 'usb-off', serial: 'usb-off', online: false, transport: 'usb' }),
    ]);
    expect(devices).toHaveLength(1);
  });
});
