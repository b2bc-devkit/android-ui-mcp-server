/**
 * `useAppUpdate` — frontend state/actions for the native application updater.
 *
 * The backend owns all package-manager work (Homebrew on macOS). This hook
 * polls only the in-memory status, triggers the first check when the UI opens
 * before the backend's delayed automatic check, and exposes Devin-style
 * check/install/restart actions.
 */
import { useQuery, useQueryClient } from '@tanstack/react-query';
import { useCallback, useEffect } from 'react';
import { nativeClient } from '../nativeClient.js';
import type { AppUpdateStatus } from '../types.js';

const APP_UPDATE_QUERY_KEY = ['app-update-status'] as const;
const APP_UPDATE_STATUS_REFETCH_MS = 3_000;

/** Return value of {@link useAppUpdate}. */
export interface AppUpdateController {
  /** Latest updater status, undefined until the first native call resolves. */
  status: AppUpdateStatus | undefined;
  /** Error from the lightweight status poller. */
  statusError: Error | null;
  /** Check for an update; installs it automatically when one is available. */
  checkNow: () => Promise<AppUpdateStatus>;
  /** Retry installing the already discovered update after an install failure. */
  installUpdate: () => Promise<AppUpdateStatus>;
  /** Restart into the already installed update. */
  restartToUpdate: () => Promise<{ success: boolean }>;
  /** Quit the app and remove the package-manager installation entirely. */
  uninstall: () => Promise<{ success: boolean }>;
}

/**
 * Polls updater status and exposes update actions.
 *
 * @returns The {@link AppUpdateController} for the header update control.
 */
export function useAppUpdate(): AppUpdateController {
  const queryClient = useQueryClient();
  const query = useQuery({
    queryKey: APP_UPDATE_QUERY_KEY,
    queryFn: () => nativeClient.getAppUpdateStatus(),
    refetchInterval: APP_UPDATE_STATUS_REFETCH_MS,
    refetchIntervalInBackground: true,
    retry: 1,
  });

  const checkNow = useCallback(async () => {
    const status = await nativeClient.checkAppUpdate();
    queryClient.setQueryData(APP_UPDATE_QUERY_KEY, status);
    return status;
  }, [queryClient]);

  const installUpdate = useCallback(async () => {
    const status = await nativeClient.installAppUpdate();
    queryClient.setQueryData(APP_UPDATE_QUERY_KEY, status);
    return status;
  }, [queryClient]);

  const restartToUpdate = useCallback(() => nativeClient.restartToUpdate(), []);

  const uninstall = useCallback(() => nativeClient.uninstallApp(), []);

  // Opening the UI should behave like Devin: an update check starts promptly
  // even though the tray app's background checker intentionally waits a few
  // seconds after process startup. The backend deduplicates overlapping runs.
  useEffect(() => {
    if (query.data?.phase !== 'unchecked') return;
    void checkNow().catch((error: unknown) => {
      console.error('[useAppUpdate] initial update check failed:', error);
    });
  }, [checkNow, query.data?.phase]);

  return {
    status: query.data,
    statusError: query.error,
    checkNow,
    installUpdate,
    restartToUpdate,
    uninstall,
  };
}
