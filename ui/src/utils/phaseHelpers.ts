/**
 * Helpers for mapping setup phase values to localized display strings.
 *
 * The wizard has 13 possible phases (see `SETUP_PHASES` in `types.ts`).
 * Each phase has a corresponding i18n key. This module centralizes the
 * mapping so that both the Diagnostics header and the Wizard component
 * can reuse it.
 */

import type { SetupPhase } from '../types.js';

/**
 * Maps a `SetupPhase` to its i18n key in the `UiStrings` bundle.
 * The returned key can be passed directly to `t()`.
 */
const PHASE_I18N_KEYS: Record<SetupPhase, string> = {
  init: 'phaseInit',
  'waiting-choice': 'phaseWaitingChoice',
  'waiting-pairing-method': 'phaseWaitingPairingMethod',
  'discovering-pairing-endpoint': 'phaseDiscoveringPairingEndpoint',
  pairing: 'phasePairing',
  'discovering-connect-endpoint': 'phaseDiscoveringConnectEndpoint',
  'waiting-connect-endpoint': 'phaseWaitingConnectEndpoint',
  'waiting-manual-fallback': 'phaseWaitingManualFallback',
  completed: 'phaseCompleted',
  finished: 'phaseFinished',
  timeout: 'phaseTimeout',
  error: 'phaseError'
};

/**
 * Returns the localized display string for a setup phase.
 *
 * @param phase - The current setup phase.
 * @param t - Translation function `(key: string) => string`.
 * @returns Localized phase label.
 */
export function getPhaseDisplay(phase: SetupPhase, t: (key: string) => string): string {
  return t(PHASE_I18N_KEYS[phase]);
}

/**
 * Maps a socket state to its i18n key.
 */
const SOCKET_STATE_I18N_KEYS: Record<string, string> = {
  inactive: 'socketInactive',
  connecting: 'socketConnecting',
  connected: 'socketConnected',
  error: 'socketErrorState'
};

/**
 * Returns the localized display string for a socket state.
 * If the socket is inactive and transport is USB, a special "inactive (USB)"
 * label is used instead.
 *
 * @param socketState - Current socket state.
 * @param transport - Current transport choice.
 * @param t - Translation function.
 * @returns Localized socket state label.
 */
export function getSocketDisplay(
  socketState: string,
  transport: string | null,
  t: (key: string) => string
): string {
  if (socketState === 'inactive' && transport === 'usb') {
    return t('socketInactiveUsb');
  }
  return t(SOCKET_STATE_I18N_KEYS[socketState] || 'socketInactive');
}

/**
 * Maps a status level to its i18n key.
 */
const STATUS_LEVEL_I18N_KEYS: Record<string, string> = {
  error: 'levelError',
  warn: 'levelWarn',
  info: 'levelInfo',
  fatal: 'levelFatal'
};

/**
 * Returns the localized display string for a status level.
 *
 * @param level - Status level ('info' | 'warn' | 'error' | 'fatal').
 * @param t - Translation function.
 * @returns Localized status level label.
 */
export function getStatusLevelDisplay(level: string, t: (key: string) => string): string {
  return t(STATUS_LEVEL_I18N_KEYS[level] || 'levelInfo');
}

/**
 * Maps an uppercase log level (as received from the server) to its i18n key.
 */
const LOG_LEVEL_I18N_KEYS: Record<string, string> = {
  INFO: 'levelInfo',
  WARN: 'levelWarn',
  ERROR: 'levelError',
  FATAL: 'levelFatal'
};

/**
 * Returns the localized display string for an uppercase log level.
 *
 * @param level - Log level as received from the server ('INFO' | 'WARN' | 'ERROR' | 'FATAL').
 * @param t - Translation function.
 * @returns Localized log level label.
 */
export function getLogLevelDisplay(level: string, t: (key: string) => string): string {
  return t(LOG_LEVEL_I18N_KEYS[level] || level);
}

/**
 * Maps a log level string to an Ant Design Badge color token.
 *
 * @param level - Log level (e.g. 'ERROR', 'WARN', 'TERMINAL', 'INFO').
 * @returns Ant Design color token ('red' | 'orange' | 'cyan' | 'blue').
 */
export function logBadgeColor(level: string): string {
  if (level === 'ERROR' || level === 'FATAL') return 'red';
  if (level === 'WARN' || level === 'WARNING') return 'orange';
  if (level === 'TERMINAL') return 'cyan';
  return 'blue';
}

/**
 * Maps a log level string to an Ant Design status color token
 * (used by `<Tag color={...}>`).
 *
 * @param level - Log level.
 * @returns Ant Design color token ('error' | 'warning' | 'processing').
 */
export function levelColor(level: string): string {
  if (level === 'ERROR' || level === 'FATAL') return 'error';
  if (level === 'WARN' || level === 'WARNING') return 'warning';
  return 'processing';
}

/**
 * Maps a terminal severity string to an Ant Design Badge color token.
 *
 * @param severity - Terminal severity ('ERROR' | 'WARN' | etc.).
 * @returns Ant Design color token.
 */
export function severityBadgeColor(severity: string): string {
  if (severity === 'ERROR' || severity === 'FATAL') return 'red';
  if (severity === 'WARN' || severity === 'WARNING') return 'orange';
  return 'geekblue';
}
