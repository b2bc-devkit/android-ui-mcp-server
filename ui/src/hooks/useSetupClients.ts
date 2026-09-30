/**
 * `useSetupClients` — detect MCP-capable IDEs/AI agents and write this
 * server's config into the selected clients.
 *
 * Owns the client list, selection state, loading/applying flags, and the
 * status message shown under the list.
 */

import { useCallback, useEffect, useRef, useState } from 'react';
import { nativeClient } from '../nativeClient.js';
import { debugLog } from '../utils/debugLog.js';

/** A detected MCP-capable client (IDE or agent) as reported by `setup.detect`. */
export interface SetupClient {
  id: string;
  displayName: string;
  kind: 'ide' | 'agent';
  installed: boolean;
  configPath: string | null;
  alreadyConfigured: boolean;
}

interface SetupResult {
  id: string;
  ok: boolean;
  created: boolean;
  configPath: string | null;
  error?: string;
}

type MessageTone = 'info' | 'warn' | 'error';

/**
 * Return value of {@link useSetupClients}.
 */
export interface SetupClientsState {
  /** Detected clients. */
  clients: SetupClient[];
  /** Currently selected client IDs. */
  selectedIds: Set<string>;
  /** Whether the detection request is in flight. */
  loading: boolean;
  /** Whether an apply request is in flight. */
  applying: boolean;
  /** Status message shown below the list (empty = hidden). */
  message: string;
  /** Tone of the status message. */
  messageTone: MessageTone;
  /** Re-run `setup.detect`. */
  fetchClients: () => Promise<void>;
  /** Toggle a client's selection state. */
  toggleClient: (id: string) => void;
  /** Write config into all selected clients via `setup.apply`. */
  handleApply: () => Promise<void>;
}

/**
 * Hook implementing the Setup section's detect/select/apply flow.
 *
 * @param t - Translation function for the active locale.
 * @param sectionExpanded - Whether the setup section is currently expanded
 *   (detection runs whenever it becomes expanded).
 * @returns The {@link SetupClientsState} bundle.
 */
export function useSetupClients(
  t: (key: string) => string,
  sectionExpanded: boolean,
): SetupClientsState {
  const [clients, setClients] = useState<SetupClient[]>([]);
  const [selectedIds, setSelectedIds] = useState<Set<string>>(new Set());
  const [loading, setLoading] = useState(false);
  const [applying, setApplying] = useState(false);
  const [message, setMessage] = useState<string>('');
  const [messageTone, setMessageTone] = useState<MessageTone>('info');

  const mountedRef = useRef(true);
  useEffect(() => {
    debugLog('[useSetupClients] effect: mount');
    mountedRef.current = true;
    return () => {
      debugLog('[useSetupClients] effect: unmount');
      mountedRef.current = false;
    };
  }, []);

  const fetchClients = useCallback(async () => {
    debugLog('[useSetupClients] fetching clients via setup.detect');
    setLoading(true);
    setMessage('');
    try {
      const data = await nativeClient.command<SetupClient[]>('setup.detect', {});
      debugLog('[useSetupClients] clients detected: ', data.length);
      if (mountedRef.current) {
        setClients(data);
        setSelectedIds(
          new Set(data.filter((c) => c.installed || c.alreadyConfigured).map((c) => c.id)),
        );
      }
    } catch (error: unknown) {
      console.error('[useSetupClients] failed to detect clients: ', error);
      if (mountedRef.current) {
        const err = error as { message?: string };
        setMessage(t('setupDetectError') || `Detection failed: ${err.message ?? 'unknown'}`);
        setMessageTone('error');
      }
    } finally {
      if (mountedRef.current) setLoading(false);
    }
  }, [t]);

  useEffect(() => {
    debugLog('[useSetupClients] effect: expanded state changed', { sectionExpanded });
    if (sectionExpanded) {
      void fetchClients();
    }
  }, [sectionExpanded, fetchClients]);

  const toggleClient = useCallback((id: string) => {
    debugLog('[useSetupClients] action: toggle client selection: ', id);
    setSelectedIds((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  }, []);

  const handleApply = useCallback(async () => {
    if (selectedIds.size === 0) {
      console.warn('[useSetupClients] apply attempted with no clients selected');
      setMessage(t('setupSelectAtLeastOne') || 'Select at least one client.');
      setMessageTone('warn');
      return;
    }
    debugLog('[useSetupClients] applying config to clients: ', Array.from(selectedIds));
    setApplying(true);
    setMessage('');
    try {
      const results = await nativeClient.command<SetupResult[]>('setup.apply', {
        ids: Array.from(selectedIds),
      });
      debugLog('[useSetupClients] config apply results: ', results);
      const failed = results.filter((r) => !r.ok);
      const added = results.filter((r) => r.ok && r.created);
      const updated = results.filter((r) => r.ok && !r.created);
      if (mountedRef.current) {
        if (failed.length > 0) {
          setMessage(
            `${t('setupApplyFailed') || 'Failed for'} ${failed.map((r) => r.id).join(', ')}.`,
          );
          setMessageTone('error');
        } else if (added.length > 0 || updated.length > 0) {
          setMessage(
            [
              added.length > 0 ? `${t('setupAdded') || 'Added'} ${added.length}.` : '',
              updated.length > 0 ? `${t('setupUpdated') || 'Updated'} ${updated.length}.` : '',
            ]
              .filter(Boolean)
              .join(' ') ||
              t('setupApplySuccess') ||
              'Configuration applied.',
          );
          setMessageTone('info');
        } else {
          setMessage(t('setupApplySuccess') || 'Configuration applied.');
          setMessageTone('info');
        }
        await fetchClients();
      }
    } catch (error: unknown) {
      console.error('[useSetupClients] failed to apply config: ', error);
      if (mountedRef.current) {
        const err = error as { message?: string };
        setMessage(`${t('setupApplyError') || 'Apply failed'}: ${err.message ?? 'unknown'}`);
        setMessageTone('error');
      }
    } finally {
      if (mountedRef.current) setApplying(false);
    }
  }, [selectedIds, t, fetchClients]);

  return {
    clients,
    selectedIds,
    loading,
    applying,
    message,
    messageTone,
    fetchClients,
    toggleClient,
    handleApply,
  };
}
