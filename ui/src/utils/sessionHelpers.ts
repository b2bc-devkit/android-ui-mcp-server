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
  if (session.transport === 'usb') {
    const prefix = session.isEmulator ? 'emulator' : 'usb';
    return `${prefix}:${session.serial || session.label}`;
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
  for (const session of sessions) {
    const key = getSessionDedupKey(session);
    const existing = deduped.get(key);
    if (!existing) {
      deduped.set(key, session);
      continue;
    }
    const preferIncoming =
      Number(Boolean(session.online)) * 100 +
        Number(session.state === 'connected') * 10 +
        session.label.length >=
      Number(Boolean(existing.online)) * 100 +
        Number(existing.state === 'connected') * 10 +
        existing.label.length;
    deduped.set(key, preferIncoming ? { ...existing, ...session } : { ...session, ...existing });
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
export const normalizeSnapshot = (value?: Partial<Snapshot>): Snapshot => ({
  ...EMPTY_SNAPSHOT,
  ...value,
  // biome-ignore lint/style/noNonNullAssertion: Array.isArray guarantees the value is defined
  logs: Array.isArray(value?.logs) ? value!.logs.slice(-1000) : [...EMPTY_SNAPSHOT.logs],
  activeSessions: Array.isArray(value?.activeSessions)
    ? // biome-ignore lint/style/noNonNullAssertion: Array.isArray guarantees the value is defined
      dedupeSessions([...value!.activeSessions])
    : [],
  activeTools: Array.isArray(value?.activeTools)
    ? // biome-ignore lint/style/noNonNullAssertion: Array.isArray guarantees the value is defined
      [...value!.activeTools]
    : [],
  aiAgents: Array.isArray(value?.aiAgents)
    ? // biome-ignore lint/style/noNonNullAssertion: Array.isArray guarantees the value is defined
      [...value!.aiAgents]
    : [],
  toolProgress: Array.isArray(value?.toolProgress)
    ? // biome-ignore lint/style/noNonNullAssertion: Array.isArray guarantees the value is defined
      [...value!.toolProgress]
    : [],
});
