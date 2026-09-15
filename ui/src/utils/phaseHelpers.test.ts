import { describe, expect, it } from 'vitest';
import type { SetupPhase } from '../types.js';
import {
  getLogLevelDisplay,
  getPhaseDisplay,
  getChannelDisplay,
  getStatusLevelDisplay,
  levelColor,
} from './phaseHelpers.js';

/// Identity translation function â€” returns the i18n key as-is so tests can
/// verify which key was looked up without depending on a real i18n bundle.
const t = (key: string) => key;

describe('phaseHelpers.getPhaseDisplay', () => {
  const phases: SetupPhase[] = [
    'init',
    'waiting-choice',
    'waiting-pairing-method',
    'discovering-pairing-endpoint',
    'pairing',
    'discovering-connect-endpoint',
    'waiting-connect-endpoint',
    'waiting-manual-fallback',
    'completed',
    'finished',
    'timeout',
    'error',
  ];

  it('returns a non-empty i18n key for every known phase', () => {
    for (const phase of phases) {
      const key = getPhaseDisplay(phase, t);
      expect(key).toBeTruthy();
      expect(key.startsWith('phase')).toBe(true);
    }
  });

  it('returns phaseInit for init phase', () => {
    expect(getPhaseDisplay('init', t)).toBe('phaseInit');
  });

  it('returns phaseError for error phase', () => {
    expect(getPhaseDisplay('error', t)).toBe('phaseError');
  });

  it('returns phaseCompleted for completed phase', () => {
    expect(getPhaseDisplay('completed', t)).toBe('phaseCompleted');
  });
});

describe('phaseHelpers.getChannelDisplay', () => {
  it('returns channelInactive for inactive state', () => {
    expect(getChannelDisplay('inactive', 'wifi', t)).toBe('channelInactive');
  });

  it('returns channelInactiveUsb for inactive + USB transport', () => {
    expect(getChannelDisplay('inactive', 'usb', t)).toBe('channelInactiveUsb');
  });

  it('returns channelConnecting for connecting state', () => {
    expect(getChannelDisplay('connecting', 'wifi', t)).toBe('channelConnecting');
  });

  it('returns channelConnected for connected state', () => {
    expect(getChannelDisplay('connected', 'wifi', t)).toBe('channelConnected');
  });

  it('returns channelErrorState for error state', () => {
    expect(getChannelDisplay('error', 'wifi', t)).toBe('channelErrorState');
  });

  it('falls back to channelInactive for unknown state', () => {
    expect(getChannelDisplay('unknown-state', 'wifi', t)).toBe('channelInactive');
  });

  it('does not use USB label when transport is not usb', () => {
    expect(getChannelDisplay('inactive', 'emulator', t)).toBe('channelInactive');
    expect(getChannelDisplay('inactive', null, t)).toBe('channelInactive');
  });
});

describe('phaseHelpers.getStatusLevelDisplay', () => {
  it('returns correct keys for known levels', () => {
    expect(getStatusLevelDisplay('error', t)).toBe('levelError');
    expect(getStatusLevelDisplay('warn', t)).toBe('levelWarn');
    expect(getStatusLevelDisplay('info', t)).toBe('levelInfo');
    expect(getStatusLevelDisplay('fatal', t)).toBe('levelFatal');
  });

  it('falls back to levelInfo for unknown level', () => {
    expect(getStatusLevelDisplay('unknown', t)).toBe('levelInfo');
  });
});

describe('phaseHelpers.getLogLevelDisplay', () => {
  it('maps uppercase log levels to i18n keys', () => {
    expect(getLogLevelDisplay('INFO', t)).toBe('levelInfo');
    expect(getLogLevelDisplay('WARN', t)).toBe('levelWarn');
    expect(getLogLevelDisplay('WARNING', t)).toBe('levelWarn');
    expect(getLogLevelDisplay('ERROR', t)).toBe('levelError');
    expect(getLogLevelDisplay('FATAL', t)).toBe('levelFatal');
    expect(getLogLevelDisplay('DEBUG', t)).toBe('levelDebug');
    expect(getLogLevelDisplay('TERMINAL', t)).toBe('levelTerminal');
  });

  it('passes through unknown levels as-is', () => {
    expect(getLogLevelDisplay('CUSTOM', t)).toBe('CUSTOM');
  });
});

describe('phaseHelpers.levelColor', () => {
  it('returns error for ERROR and FATAL', () => {
    expect(levelColor('ERROR')).toBe('error');
    expect(levelColor('FATAL')).toBe('error');
  });

  it('returns warning for WARN and WARNING', () => {
    expect(levelColor('WARN')).toBe('warning');
    expect(levelColor('WARNING')).toBe('warning');
  });

  it('returns processing for other levels', () => {
    expect(levelColor('INFO')).toBe('processing');
    expect(levelColor('DEBUG')).toBe('processing');
    expect(levelColor('')).toBe('processing');
  });
});
