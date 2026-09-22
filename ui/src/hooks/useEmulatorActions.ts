/**
 * `useEmulatorActions` — start/stop/delete/rename mutations for AVDs.
 *
 * Owns the `actionInFlight` key (`start:<name>` / `stop:<name>` / …) so rows
 * can show a busy state, plus the rename modal state (`renameTarget` +
 * `renameValue`). All mutations go through `nativeClient.command` and end
 * with a list refresh.
 */

import { Modal } from 'antd';
import { useCallback, useEffect, useRef, useState } from 'react';
import { nativeClient } from '../nativeClient.js';
import type { EmulatorAvd } from './useEmulators.js';
import { formatTemplate } from '../utils/formatHelpers.js';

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
}

/**
 * Return value of {@link useEmulatorActions}.
 */
export interface EmulatorActions {
  /** In-flight action key (`<op>:<name>`), or null when idle. */
  actionInFlight: string | null;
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
}: UseEmulatorActionsArgs): EmulatorActions {
  const [actionInFlight, setActionInFlight] = useState<string | null>(null);
  const [renameTarget, setRenameTarget] = useState<EmulatorAvd | null>(null);
  const [renameValue, setRenameValue] = useState('');

  const mountedRef = useRef(true);
  useEffect(() => {
    console.debug('[useEmulatorActions] effect: mount');
    mountedRef.current = true;
    return () => {
      console.debug('[useEmulatorActions] effect: unmount');
      mountedRef.current = false;
    };
  }, []);

  const handleStart = useCallback(
    async (avd: EmulatorAvd) => {
      console.debug('[useEmulatorActions] starting emulator: ', avd.name);
      setActionInFlight(`start:${avd.name}`);
      try {
        const data = await nativeClient.command<CommandResult>('emulators.start', {
          name: avd.name,
        });
        if (!data.success) throw new Error(data.error || 'Failed');
        console.debug('[useEmulatorActions] emulator started successfully: ', avd.name);
        if (mountedRef.current) {
          showInfo(t('emulatorsActionStarted'));
          onRefresh();
        }
      } catch (error) {
        console.error('[useEmulatorActions] failed to start emulator: ', error);
        if (mountedRef.current) showError(t('emulatorsActionError'), error, { t });
      } finally {
        if (mountedRef.current) setActionInFlight(null);
      }
    },
    [showInfo, onRefresh, showError, t],
  );

  const handleStop = useCallback(
    async (avd: EmulatorAvd) => {
      if (!avd.serial) return;
      console.debug('[useEmulatorActions] stopping emulator: ', avd.name, {
        serial: avd.serial,
      });
      setActionInFlight(`stop:${avd.name}`);
      try {
        const data = await nativeClient.command<CommandResult>('emulators.stop', {
          name: avd.name,
          serial: avd.serial,
        });
        if (!data.success) throw new Error(data.error || 'Failed');
        console.debug('[useEmulatorActions] emulator stopped successfully: ', avd.name);
        if (mountedRef.current) {
          showSuccess(t('emulatorsActionStopped'));
          onRefresh();
        }
      } catch (error) {
        console.error('[useEmulatorActions] failed to stop emulator: ', error);
        if (mountedRef.current) showError(t('emulatorsActionError'), error, { t });
      } finally {
        if (mountedRef.current) setActionInFlight(null);
      }
    },
    [showSuccess, onRefresh, showError, t],
  );

  const handleDelete = useCallback(
    (avd: EmulatorAvd) => {
      console.debug('[useEmulatorActions] delete confirm dialog: ', avd.name);
      Modal.confirm({
        title: t('emulatorsDeleteConfirmTitle'),
        content: formatTemplate(t('emulatorsDeleteConfirmContent'), { name: avd.name }),
        okType: 'danger',
        okText: t('emulatorsDelete'),
        cancelText: t('close'),
        onOk: async () => {
          console.debug('[useEmulatorActions] deleting emulator: ', avd.name);
          setActionInFlight(`delete:${avd.name}`);
          try {
            const data = await nativeClient.command<CommandResult>('emulators.delete', {
              name: avd.name,
            });
            if (!data.success) throw new Error(data.error || 'Failed');
            console.debug('[useEmulatorActions] emulator deleted successfully: ', avd.name);
            if (mountedRef.current) {
              showSuccess(t('emulatorsActionDeleted'));
              onRefresh();
            }
          } catch (error) {
            console.error('[useEmulatorActions] failed to delete emulator: ', error);
            if (mountedRef.current) showError(t('emulatorsActionError'), error, { t });
          } finally {
            if (mountedRef.current) setActionInFlight(null);
          }
        },
      });
    },
    [showSuccess, onRefresh, showError, t],
  );

  const openRenameModal = useCallback((avd: EmulatorAvd) => {
    console.debug('[useEmulatorActions] action: open rename modal for: ', avd.name);
    setRenameTarget(avd);
    setRenameValue(avd.name);
  }, []);

  const cancelRename = useCallback(() => {
    console.debug('[useEmulatorActions] action: rename cancelled');
    setRenameTarget(null);
  }, []);

  const submitRename = useCallback(async () => {
    if (!renameTarget) return;
    const newName = renameValue.trim();
    if (!newName || newName === renameTarget.name) {
      setRenameTarget(null);
      return;
    }
    console.debug('[useEmulatorActions] renaming emulator: ', renameTarget.name, '→', newName);
    setActionInFlight(`rename:${renameTarget.name}`);
    try {
      const data = await nativeClient.command<CommandResult>('emulators.rename', {
        name: renameTarget.name,
        newName,
      });
      if (!data.success) throw new Error(data.error || 'Failed');
      console.debug(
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
    } finally {
      if (mountedRef.current) setActionInFlight(null);
    }
  }, [renameTarget, renameValue, showSuccess, t, onRefresh, showError]);

  return {
    actionInFlight,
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
