/**
 * Pure helper functions for normalizing snapshots and deduplicating active
 * ADB sessions. These have no React dependencies and can be unit-tested in
 * isolation.
 */

import { type ActiveSession, EMPTY_SNAPSHOT, type Snapshot } from '../types.js';

/**
 * Generate a deduplication key for a session.
 *
 * For USB sessions the key is `usb:${serial || label}`.
 * For WiFi sessions the key prefers an endpoint/serial value that contains
 * a colon (e.g. `192.168.1.10:5555`), falling back to the label.
 *
 * @param session - The active session to build a key for.
 * @returns A string key used to identify duplicate sessions.
 */
export const getSessionDedupKey = (session: ActiveSession): string => {
  if (session.transport === 'usb' || session.transport === 'emulator') {
    return `${session.transport}:${session.serial || session.label}`;
  }
  const endpointLike = [session.endpoint, session.serial].find(
    (value): value is string =>
      typeof value === 'string' && value.trim().length > 0 && value.includes(':'),
  );
  return endpointLike ? `wifi:${endpointLike}` : `wifi:${session.label}`;
};

/**
 * Remove duplicate sessions from a list, preferring sessions that are online,
 * connected, and have longer labels.
 *
 * When two sessions share the same dedup key, the incoming session is kept if
 * its priority score (`online`×100 + `connected`×10 + label length) is greater
 * than or equal to the existing one's. The merged result combines both objects,
 * with the preferred session's fields taking precedence.
 *
 * @param sessions - The raw list of active sessions (may contain duplicates).
 * @returns A deduplicated array of active sessions.
 */
const dedupeSessions = (sessions: ActiveSession[]): ActiveSession[] => {
  const deduped = new Map<string, ActiveSession>();
  let duplicates = 0;
  for (const session of sessions) {
    const key = getSessionDedupKey(session);
    const existing = deduped.get(key);
    if (!existing) {
      deduped.set(key, session);
      continue;
    }
    duplicates += 1;
    const preferIncoming =
      Number(Boolean(session.online)) * 100 +
        Number(session.state === 'connected') * 10 +
        session.label.length >=
      Number(Boolean(existing.online)) * 100 +
        Number(existing.state === 'connected') * 10 +
        existing.label.length;
    deduped.set(key, preferIncoming ? { ...existing, ...session } : { ...session, ...existing });
  }
  if (duplicates > 0) {
    console.debug(`[sessionHelpers] dedupeSessions: ${sessions.length} → ${deduped.size} (removed ${duplicates} duplicates)`);
  }
  return Array.from(deduped.values());
};

/**
 * Normalize a partial snapshot into a complete `Snapshot` object.
 *
 * Merges the partial value with {@link EMPTY_SNAPSHOT}, limits logs to the
 * last 1000 entries, deduplicates active sessions, and shallow-copies the
 * remaining arrays to avoid shared mutable references.
 *
 * @param value - An optional partial snapshot to normalize.
 * @returns A fully populated `Snapshot` with safe array copies.
 */
/**
 * Build a human-readable description for a single session, combining the
 * connection state, online status, serial, and endpoint.
 *
 * @param session - The active session to describe.
 * @param t - Translation function keyed by UI string key.
 * @returns The formatted description string.
 */
export const formatSessionDescription = (
  session: ActiveSession,
  t: (key: string) => string,
): string => {
  const parts = [
    session.state === 'connected' ? t('sessionStateConnected') : t('sessionStatePending'),
    session.online === false ? t('sessionOnlineNo') : t('sessionOnlineYes'),
  ];

  const details = [session.serial?.trim(), session.endpoint?.trim()]
    .filter((value): value is string => Boolean(value))
    .filter((value, index, values) => values.indexOf(value) === index);

  return [...parts, ...details].join(' • ');
};

export const normalizeSnapshot = (value?: Partial<Snapshot>): Snapshot => ({
  ...EMPTY_SNAPSHOT,
  ...value,
  // oxlint-disable-next-line typescript/no-non-null-assertion
  logs: Array.isArray(value?.logs) ? value!.logs.slice(-1000) : [...EMPTY_SNAPSHOT.logs],
  activeSessions: Array.isArray(value?.activeSessions)
    ? // oxlint-disable-next-line typescript/no-non-null-assertion
      dedupeSessions([...value!.activeSessions])
    : [],
  activeTools: Array.isArray(value?.activeTools)
    ? // oxlint-disable-next-line typescript/no-non-null-assertion
      [...value!.activeTools]
    : [],
  aiAgents: Array.isArray(value?.aiAgents)
    ? // oxlint-disable-next-line typescript/no-non-null-assertion
      value!.aiAgents.map((agent) =>
        Object.assign({}, agent, {
          activeTools: Array.isArray(agent.activeTools) ? agent.activeTools : [],
        }),
      )
    : [],
  toolProgress: Array.isArray(value?.toolProgress)
    ? // oxlint-disable-next-line typescript/no-non-null-assertion
      [...value!.toolProgress]
    : [],
});
