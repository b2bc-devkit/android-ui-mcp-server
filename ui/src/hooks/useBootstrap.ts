/**
 * React hook that fetches bootstrap data via the native Tauri
 * `get_bootstrap` invoke command (`nativeClient.getBootstrap()`) using
 * TanStack Query.
 *
 * The bootstrap payload contains the initial QR code image, service name,
 * ADB runtime info, and diagnostics snapshot needed on first page load.
 * `AppRuntime` is created in `setup()` before the WebView loads, so the first
 * call normally succeeds — a short fixed-delay retry (`retry: 3`, 500ms)
 * only covers a transient race. A manual `refetch()` is used to pick up a
 * freshly generated QR code when a secondary pairing cycle begins.
 *
 * This hook does **not** manage any state of its own; it simply returns
 * the query result. The caller is responsible for processing the returned
 * {@link BootstrapPayload} (e.g. populating QR/service-name/ADB state)
 * and reacting to errors.
 *
 * @returns The bootstrap query result: `data`, `error`, and `refetch`.
 */
import { useQuery } from '@tanstack/react-query';

import { nativeClient } from '../nativeClient.js';
import type { BootstrapPayload } from '../types.js';

export function useBootstrap(): {
  data: BootstrapPayload | undefined;
  error: Error | null;
  refetch: () => void;
} {
  const query = useQuery({
    queryKey: ['startup-bootstrap'],
    queryFn: async () => {
      return await nativeClient.getBootstrap();
    },
    staleTime: Number.POSITIVE_INFINITY,
    gcTime: Number.POSITIVE_INFINITY,
    retry: 3,
    retryDelay: 500,
    refetchOnWindowFocus: false,
  });

  return {
    data: query.data,
    error: query.error,
    refetch: () => {
      void query.refetch();
    },
  };
}
