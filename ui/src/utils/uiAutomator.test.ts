import { describe, expect, it } from 'vitest';
import type { ActiveSession } from '../types.js';
import {
  aggregateUiAutomatorTone,
  formatUiAutomatorStatus,
  uiAutomatorDevices,
} from './uiAutomator.js';

const t = (key: string) => key;
const session = (over: Partial<ActiveSession>): ActiveSession => ({
  id: over.serial ?? 'id',
  transport: 'usb',
  state: 'connected',
  label: 'dev',
  ...over,
});

describe('uiAutomatorDevices', () => {
  it('keeps online devices with a serial and defaults to stopped', () => {
    const devices = uiAutomatorDevices([
      session({ serial: 'a', model: 'Pixel' }),
      session({ serial: 'b', online: false }),
      session({ serial: 'c', disconnectedManually: true }),
      session({ id: 'pending' }),
    ]);
    expect(devices).toEqual([
      { id: 'a', serial: 'a', label: 'Pixel (a)', status: { state: 'stopped' } },
    ]);
  });

  it('exposes the device serial for the restart command', () => {
    const devices = uiAutomatorDevices([session({ serial: 'emulator-5554' })]);
    expect(devices[0].serial).toBe('emulator-5554');
  });
});

describe('aggregateUiAutomatorTone', () => {
  const dev = (state: 'running' | 'starting' | 'error' | 'stopped') => ({
    id: state,
    label: state,
    status: { state },
  });
  it('prioritises error, then busy, then ok', () => {
    expect(aggregateUiAutomatorTone([])).toBe('idle');
    expect(aggregateUiAutomatorTone([dev('running'), dev('error')])).toBe('error');
    expect(aggregateUiAutomatorTone([dev('running'), dev('starting')])).toBe('busy');
    expect(aggregateUiAutomatorTone([dev('running')])).toBe('ok');
    expect(aggregateUiAutomatorTone([dev('running'), dev('stopped')])).toBe('idle');
  });
});

describe('formatUiAutomatorStatus', () => {
  it('joins state, version, port and message', () => {
    expect(
      formatUiAutomatorStatus(t, { state: 'running', version: '10.6.6', localPort: 5000 }),
    ).toBe('uiAutomatorStateRunning • v10.6.6 • 127.0.0.1:5000');
    expect(formatUiAutomatorStatus(t, { state: 'error', message: 'boom' })).toBe(
      'uiAutomatorStateError • boom',
    );
  });
});
