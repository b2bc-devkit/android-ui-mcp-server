/**
 * `useEmulatorActions` — start/stop/delete/rename mutations for AVDs.
 *
 * Owns the `pendingActions` key set (`start:<name>` / `stop:<name>` / …) so
 * rows can show a busy state, plus the rename modal state (`renameTarget` +
 * `renameValue`). All mutations go through `nativeClient.command` and end
 * with a list refresh.
 *
 * Start/stop pending keys deliberately outlive the command promise: the
 * backend resolves `emulators.start` as soon as the emulator process is
 * spawned, but the AVD only shows as `running` once ADB registers the new
 * serial (a few seconds later). To avoid the button flipping back to
 * "play" in the meantime, each key stays pending until the pushed `avds`
 * list reflects the target state — or a failsafe timeout expires.
 */

import { App as AntdApp } from 'antd';
import { createElement, useCallback, useEffect, useRef, useState } from 'react';
import { nativeClient } from '../nativeClient.js';
import { Codicon } from '../components/ui/Codicon.js';
import { debugLog } from '../utils/debugLog.js';
import type { EmulatorAvd } from './useEmulators.js';
import {
  EMULATOR_START_PENDING_TIMEOUT_MS,
  EMULATOR_STOP_PENDING_TIMEOUT_MS,
} from '../types.js';
import { formatTemplate } from '../utils/formatHelpers.js';


const CONFIRM_DELETE_ICON = createElement(Codicon, { name: 'warning' });
const MODAL_CLOSE_ICON = createElement(Codicon, { name: 'close' });

/** Toast callbacks passed down from the app root. */
export interface EmulatorActionToasts {
  showSuccess: (title: string) => void;
  showInfo: (title: string) => void;
  showError: (
    title: string,
    details?: string | Error | unknown,
    options?: { t?: (key: string) => string },
  ) => void;
}

/**
 * Props for the {@link useEmulatorActions} hook.
 */
export interface UseEmulatorActionsArgs extends EmulatorActionToasts {
  /** Translation function for the active locale. */
  t: (key: string) => string;
  /** Force an immediate refresh of the AVD list. */
  onRefresh: () => void;
  /**
   * Current AVD list — start/stop pending keys clear once the list reflects
   * the action's target state (`running` / stopped).
   */
  avds: EmulatorAvd[];
  /**
   * Called once a started AVD first shows as `running` in the pushed list —
   * receives its serial so the caller can auto-open the live preview.
   * Never fires when the start fails or the wait times out.
   */
  onStarted?: (serial: string, avd: EmulatorAvd) => void;
}

/**
 * Return value of {@link useEmulatorActions}.
 */
export interface EmulatorActions {
  /**
   * Set of in-flight action keys (`<op>:<name>`). A row is busy while any
   * key matching its AVD name is present; the specific action's button
   * shows a spinner while its own key is present.
   */
  pendingActions: ReadonlySet<string>;
  /** Start an AVD. */
  handleStart: (avd: EmulatorAvd) => Promise<void>;
  /** Stop a running AVD. */
  handleStop: (avd: EmulatorAvd) => Promise<void>;
  /** Ask for confirmation, then delete an AVD. */
  handleDelete: (avd: EmulatorAvd) => void;
  /** AVD currently targeted by the rename modal, or null when closed. */
  renameTarget: EmulatorAvd | null;
  /** Current rename input value. */
  renameValue: string;
  setRenameValue: (value: string) => void;
  /** Open the rename modal for an AVD. */
  openRenameModal: (avd: EmulatorAvd) => void;
  /** Close the rename modal without saving. */
  cancelRename: () => void;
  /** Submit the rename. */
  submitRename: () => Promise<void>;
}

interface CommandResult {
  success: boolean;
  error?: string;
}

/**
 * A pending action waiting for the AVD list to reflect its target state.
 */
interface PendingExpectation {
  /** Returns true once `avds` reflects the action's target state. */
  satisfied: (avds: EmulatorAvd[]) => boolean;
  /** Failsafe timer that clears the pending key even if no update arrives. */
  timer: number;
  /** Optional callback fired once when `satisfied` first returns true. */
  onSatisfied?: (avds: EmulatorAvd[]) => void;
}

/**
 * Hook implementing all AVD mutations.
 *
 * @param args - The {@link UseEmulatorActionsArgs} for the hook.
 * @returns The {@link EmulatorActions} bundle.
 */
export function useEmulatorActions({
  t,
  showSuccess,
  showInfo,
  showError,
  onRefresh,
  avds,
  onStarted,
}: UseEmulatorActionsArgs): EmulatorActions {
  const { modal: confirmModal } = AntdApp.useApp();
  const [pendingActions, setPendingActions] = useState<ReadonlySet<string>>(new Set());
  const [renameTarget, setRenameTarget] = useState<EmulatorAvd | null>(null);
  const [renameValue, setRenameValue] = useState('');

  const mountedRef = useRef(true);
  /// Latest `avds` prop — lets `expectTransition` bail early when the list
  /// already reflects the target state (e.g. `emulators.stop` broadcasts
  /// the refreshed list before the command promise resolves).
  const avdsRef = useRef(avds);
  /// Start/stop actions waiting for the pushed AVD list to catch up.
  const expectationsRef = useRef(new Map<string, PendingExpectation>());

  const setPending = useCallback((key: string) => {
    setPendingActions((prev) => (prev.has(key) ? prev : new Set(prev).add(key)));
  }, []);

  const clearPending = useCallback((key: string) => {
    setPendingActions((prev) => {
      if (!prev.has(key)) return prev;
      const next = new Set(prev);
      next.delete(key);
      return next;
    });
  }, []);

  useEffect(() => {
    debugLog('[useEmulatorActions] effect: mount');
    const expectations = expectationsRef.current;
    mountedRef.current = true;
    return () => {
      debugLog('[useEmulatorActions] effect: unmount');
      mountedRef.current = false;
      for (const expectation of expectations.values()) {
        window.clearTimeout(expectation.timer);
      }
      expectations.clear();
    };
  }, []);

  /**
   * Keep `key` pending until `satisfied(avds)` returns true, with a
   * failsafe timeout so the spinner can never get stuck.
   */
  const expectTransition = useCallback(
    (
      key: string,
      satisfied: (avds: EmulatorAvd[]) => boolean,
      timeoutMs: number,
      onSatisfied?: (avds: EmulatorAvd[]) => void,
    ) => {
      if (satisfied(avdsRef.current)) {
        clearPending(key);
        onSatisfied?.(avdsRef.current);
        return;
      }
      const existing = expectationsRef.current.get(key);
      if (existing) window.clearTimeout(existing.timer);
      const timer = window.setTimeout(() => {
        debugLog('[useEmulatorActions] transition timed out, clearing pending: ', key);
        expectationsRef.current.delete(key);
        clearPending(key);
      }, timeoutMs);
      expectationsRef.current.set(key, { satisfied, timer, onSatisfied });
    },
    [clearPending],
  );

  useEffect(() => {
    avdsRef.current = avds;
  }, [avds]);

  // Resolve pending start/stop expectations whenever the pushed AVD list
  // reflects the target state (e.g. the new emulator serial appears).
  useEffect(() => {
    const expectations = expectationsRef.current;
    if (expectations.size === 0) return;
    for (const [key, expectation] of expectations) {
      if (expectation.satisfied(avds)) {
        window.clearTimeout(expectation.timer);
        expectations.delete(key);
        clearPending(key);
        expectation.onSatisfied?.(avds);
      }
    }
  }, [avds, clearPending]);

  const handleStart = useCallback(
    async (avd: EmulatorAvd) => {
      const key = `start:${avd.name}`;
      debugLog('[useEmulatorActions] starting emulator: ', avd.name);
      setPending(key);
      try {
        const data = await nativeClient.command<CommandResult>('emulators.start', {
          name: avd.name,
        });
        if (!data.success) throw new Error(data.error || 'Failed');
        debugLog('[useEmulatorActions] emulator started successfully: ', avd.name);
        if (mountedRef.current) {
          showInfo(t('emulatorsActionStarted'));
          // Stay pending until the pushed list reports the AVD as running —
          // the command resolves right after the process is spawned, while
          // ADB only registers the new serial a few seconds later. Once it
          // does, hand the serial to `onStarted` so the live preview opens
          // for the freshly booted emulator.
          expectTransition(
            key,
            (list) => list.some((a) => a.name === avd.name && a.running),
            EMULATOR_START_PENDING_TIMEOUT_MS,
            (list) => {
              const serial = list.find((a) => a.name === avd.name && a.running)?.serial;
              if (serial) onStarted?.(serial, avd);
            },
          );
          onRefresh();
        }
      } catch (error) {
        console.error('[useEmulatorActions] failed to start emulator: ', error);
        if (mountedRef.current) {
          showError(t('emulatorsActionError'), error, { t });
          clearPending(key);
        }
      }
    },
    [showInfo, onRefresh, showError, t, setPending, clearPending, expectTransition, onStarted],
  );

  const handleStop = useCallback(
    async (avd: EmulatorAvd) => {
      if (!avd.serial) return;
      const key = `stop:${avd.name}`;
      debugLog('[useEmulatorActions] stopping emulator: ', avd.name, {
        serial: avd.serial,
      });
      setPending(key);
      try {
        const data = await nativeClient.command<CommandResult>('emulators.stop', {
          name: avd.name,
          serial: avd.serial,
        });
        if (!data.success) throw new Error(data.error || 'Failed');
        debugLog('[useEmulatorActions] emulator stopped successfully: ', avd.name);
        if (mountedRef.current) {
          showSuccess(t('emulatorsActionStopped'));
          // Stay pending until the pushed list reports the AVD as stopped —
          // `adb emu kill` returns before the serial actually disappears.
          expectTransition(
            key,
            (list) => !list.some((a) => a.name === avd.name && a.running),
            EMULATOR_STOP_PENDING_TIMEOUT_MS,
          );
          onRefresh();
        }
      } catch (error) {
        console.error('[useEmulatorActions] failed to stop emulator: ', error);
        if (mountedRef.current) {
          showError(t('emulatorsActionError'), error, { t });
          clearPending(key);
        }
      }
    },
    [showSuccess, onRefresh, showError, t, setPending, clearPending, expectTransition],
  );

  const handleDelete = useCallback(
    (avd: EmulatorAvd) => {
      debugLog('[useEmulatorActions] delete confirm dialog: ', avd.name);
      confirmModal.confirm({
        icon: CONFIRM_DELETE_ICON,
        closeIcon: MODAL_CLOSE_ICON,
        title: t('emulatorsDeleteConfirmTitle'),
        content: formatTemplate(t('emulatorsDeleteConfirmContent'), { name: avd.name }),
        okButtonProps: { danger: true },
        okText: t('emulatorsDelete'),
        cancelText: t('close'),
        onOk: async () => {
          const key = `delete:${avd.name}`;
          debugLog('[useEmulatorActions] deleting emulator: ', avd.name);
          setPending(key);
          try {
            const data = await nativeClient.command<CommandResult>('emulators.delete', {
              name: avd.name,
            });
            if (!data.success) throw new Error(data.error || 'Failed');
            debugLog('[useEmulatorActions] emulator deleted successfully: ', avd.name);
            if (mountedRef.current) {
              showSuccess(t('emulatorsActionDeleted'));
              onRefresh();
            }
          } catch (error) {
            console.error('[useEmulatorActions] failed to delete emulator: ', error);
            if (mountedRef.current) showError(t('emulatorsActionError'), error, { t });
          }
          if (mountedRef.current) clearPending(key);
        },
      });
    },
    [showSuccess, onRefresh, showError, t, setPending, clearPending, confirmModal],
  );

  const openRenameModal = useCallback((avd: EmulatorAvd) => {
    debugLog('[useEmulatorActions] action: open rename modal for: ', avd.name);
    setRenameTarget(avd);
    setRenameValue(avd.name);
  }, []);

  const cancelRename = useCallback(() => {
    debugLog('[useEmulatorActions] action: rename cancelled');
    setRenameTarget(null);
  }, []);

  const submitRename = useCallback(async () => {
    if (!renameTarget) return;
    const newName = renameValue.trim();
    if (!newName || newName === renameTarget.name) {
      setRenameTarget(null);
      return;
    }
    const key = `rename:${renameTarget.name}`;
    debugLog('[useEmulatorActions] renaming emulator: ', renameTarget.name, '→', newName);
    setPending(key);
    try {
      const data = await nativeClient.command<CommandResult>('emulators.rename', {
        name: renameTarget.name,
        newName,
      });
      if (!data.success) throw new Error(data.error || 'Failed');
      debugLog(
        '[useEmulatorActions] emulator renamed successfully: ',
        renameTarget.name,
        '→',
        newName,
      );
      if (mountedRef.current) {
        showSuccess(t('emulatorsActionRenamed'));
        setRenameTarget(null);
        onRefresh();
      }
    } catch (error) {
      console.error('[useEmulatorActions] failed to rename emulator: ', error);
      if (mountedRef.current) showError(t('emulatorsActionError'), error, { t });
    }
    if (mountedRef.current) clearPending(key);
  }, [renameTarget, renameValue, showSuccess, t, onRefresh, showError, setPending, clearPending]);

  return {
    pendingActions,
    handleStart,
    handleStop,
    handleDelete,
    renameTarget,
    renameValue,
    setRenameValue,
    openRenameModal,
    cancelRename,
    submitRename,
  };
}
