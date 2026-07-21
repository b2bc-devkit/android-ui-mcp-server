import { describe, expect, it } from 'vitest';
import type { ActiveSession, Snapshot } from '../types.js';
import { getSessionDedupKey, normalizeSnapshot } from './sessionHelpers.js';

function makeSession(overrides: Partial<ActiveSession> = {}): ActiveSession {
  return {
    id: 'serial-1',
    transport: 'usb',
    state: 'connected',
    source: 'detected',
    label: 'Pixel 7',
    serial: 'serial-1',
    online: true,
    ...overrides,
  };
}

describe('sessionHelpers.getSessionDedupKey', () => {
  it('uses transport:serial for USB sessions', () => {
    expect(
      getSessionDedupKey(makeSession({ transport: 'usb', serial: 'abc', label: 'Pixel' })),
    ).toBe('usb:abc');
  });

  it('uses transport:serial for emulator sessions', () => {
    expect(
      getSessionDedupKey(
        makeSession({ transport: 'emulator', serial: 'emulator-5554', label: 'AVD' }),
      ),
    ).toBe('emulator:emulator-5554');
  });

  it('falls back to label when serial is empty (USB)', () => {
    expect(getSessionDedupKey(makeSession({ transport: 'usb', serial: '', label: 'Pixel' }))).toBe(
      'usb:Pixel',
    );
  });

  it('prefers endpoint with colon for WiFi sessions', () => {
    expect(
      getSessionDedupKey(
        makeSession({
          transport: 'wifi',
          serial: 'device-serial',
          endpoint: '192.168.1.10:5555',
          label: 'WiFi Device',
        }),
      ),
    ).toBe('wifi:192.168.1.10:5555');
  });

  it('prefers serial with colon over label for WiFi', () => {
    expect(
      getSessionDedupKey(
        makeSession({
          transport: 'wifi',
          serial: '10.0.0.1:5555',
          endpoint: undefined,
          label: 'WiFi Device',
        }),
      ),
    ).toBe('wifi:10.0.0.1:5555');
  });

  it('falls back to label when no colon-containing endpoint/serial (WiFi)', () => {
    expect(
      getSessionDedupKey(
        makeSession({
          transport: 'wifi',
          serial: 'no-colon',
          endpoint: 'also-no-colon',
          label: 'WiFi Device',
        }),
      ),
    ).toBe('wifi:WiFi Device');
  });

  it('ignores empty/whitespace endpoint values', () => {
    expect(
      getSessionDedupKey(
        makeSession({
          transport: 'wifi',
          serial: '10.0.0.1:5555',
          endpoint: '   ',
          label: 'Device',
        }),
      ),
    ).toBe('wifi:10.0.0.1:5555');
  });
});

describe('sessionHelpers.normalizeSnapshot', () => {
  it('returns empty snapshot for undefined input', () => {
    const result = normalizeSnapshot(undefined);
    expect(result.logs).toEqual([]);
    expect(result.activeSessions).toEqual([]);
    expect(result.activeTools).toEqual([]);
    expect(result.aiAgents).toEqual([]);
    expect(result.toolProgress).toEqual([]);
  });

  it('returns empty snapshot for empty input', () => {
    const result = normalizeSnapshot({});
    expect(result.logs).toEqual([]);
    expect(result.activeSessions).toEqual([]);
  });

  it('preserves scalar fields from input', () => {
    const result = normalizeSnapshot({ phase: 'completed', socketState: 'connected' });
    expect(result.phase).toBe('completed');
    expect(result.socketState).toBe('connected');
  });

  it('limits logs to last 1000 entries', () => {
    const logs = Array.from({ length: 1500 }, (_, i) => ({ line: `log-${i}`, level: 'INFO' }));
    const result = normalizeSnapshot({ logs });
    expect(result.logs).toHaveLength(1000);
    expect(result.logs[0]).toEqual({ line: 'log-500', level: 'INFO' });
    expect(result.logs[999]).toEqual({ line: 'log-1499', level: 'INFO' });
  });

  it('deduplicates active sessions by dedup key', () => {
    const sessions = [
      makeSession({
        transport: 'usb',
        serial: 'abc',
        label: 'Pixel 7',
        state: 'pending',
        online: false,
      }),
      makeSession({
        transport: 'usb',
        serial: 'abc',
        label: 'Pixel 7 Pro',
        state: 'connected',
        online: true,
      }),
    ];
    const result = normalizeSnapshot({ activeSessions: sessions });
    // Both have dedup key "usb:abc" — should merge into one.
    expect(result.activeSessions).toHaveLength(1);
    // The connected + online session should win (higher priority score).
    expect(result.activeSessions[0].state).toBe('connected');
    expect(result.activeSessions[0].label).toBe('Pixel 7 Pro');
  });

  it('keeps sessions with different dedup keys', () => {
    const sessions = [
      makeSession({ transport: 'usb', serial: 'abc', label: 'Pixel 7' }),
      makeSession({ transport: 'usb', serial: 'xyz', label: 'Pixel 8' }),
    ];
    const result = normalizeSnapshot({ activeSessions: sessions });
    expect(result.activeSessions).toHaveLength(2);
  });

  it('shallow-copies arrays to avoid shared mutation', () => {
    const logs = [{ line: 'test', level: 'INFO' }];
    const result = normalizeSnapshot({ logs });
    expect(result.logs).not.toBe(logs);
    expect(result.logs).toEqual(logs);
  });

  it('merges with EMPTY_SNAPSHOT defaults', () => {
    const result = normalizeSnapshot({ phase: 'init' });
    // Fields not in input should come from EMPTY_SNAPSHOT defaults.
    expect(result.phase).toBe('init');
    expect(result.statusLevel).toBe('info');
    expect(result.activeSessions).toEqual([]);
    expect(result.activeTools).toEqual([]);
    expect(result.aiAgents).toEqual([]);
    expect(result.toolProgress).toEqual([]);
  });
});
