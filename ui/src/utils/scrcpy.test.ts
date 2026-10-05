import { describe, expect, it } from 'vitest';
import type { ActiveSession } from '../types.js';
import { aggregateScrcpyTone, formatScrcpyStatus, scrcpyDevices } from './scrcpy.js';

const session = (over: Partial<ActiveSession>): ActiveSession => ({
  id: over.serial ?? 'id',
  transport: 'usb',
  state: 'connected',
  label: 'dev',
  ...over,
});

describe('scrcpyDevices', () => {
  it('keeps online devices with a serial and carries the session status', () => {
    const streaming = { width: 320, height: 640, version: '3.1' };
    const devices = scrcpyDevices([
      session({ serial: 'a', model: 'Pixel', scrcpy: streaming }),
      session({ serial: 'b' }),
      session({ serial: 'c', online: false, scrcpy: streaming }),
      session({ serial: 'd', disconnectedManually: true }),
      session({ id: 'pending' }),
    ]);
    expect(devices).toEqual([
      { id: 'a', serial: 'a', label: 'Pixel (a)', status: streaming },
      { id: 'b', serial: 'b', label: 'b', status: undefined },
    ]);
  });
});

describe('aggregateScrcpyTone', () => {
  it('is ok when any device streams, idle otherwise', () => {
    expect(aggregateScrcpyTone([])).toBe('idle');
    expect(aggregateScrcpyTone([{ id: 'a', label: 'a' }])).toBe('idle');
    expect(
      aggregateScrcpyTone([
          { id: 'a', label: 'a' },
          { id: 'b', label: 'b', status: { width: 1, height: 1, version: '3.1' } },
        ]),
    ).toBe('ok');
  });
});

describe('formatScrcpyStatus', () => {
  it('joins resolution and version', () => {
    expect(formatScrcpyStatus({ width: 320, height: 640, version: '3.1' })).toBe(
      '320x640 • v3.1',
    );
  });
});
