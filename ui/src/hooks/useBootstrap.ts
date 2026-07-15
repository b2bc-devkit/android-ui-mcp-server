/**
 * React hook that fetches bootstrap data from the `/bootstrap` endpoint
 * using TanStack Query.
 *
 * The bootstrap payload contains the initial QR code image, service name,
 * ADB runtime info, and diagnostics snapshot needed on first page load.
 * The query is configured with `staleTime: Infinity` and exponential backoff
 * retry (5 attempts) so it survives the brief window where the HTTP server
 * is still starting up; a manual `refetch()` is used to pick up a freshly
 * generated QR code when a secondary pairing cycle begins.
 *
 * This hook does **not** manage any state of its own; it simply returns
 * the query result. The caller is responsible for processing the returned
 * {@link BootstrapPayload} (e.g. populating QR/service-name/ADB state)
 * and reacting to errors.
 *
 * @returns The bootstrap query result: `data`, `error`, and `refetch`.
 */
import { useQuery } from '@tanstack/react-query';

import type { BootstrapPayload } from '../types.js';

export function useBootstrap(): {
  data: BootstrapPayload | undefined;
  error: Error | null;
  refetch: () => void;
} {
  const query = useQuery({
    queryKey: ['startup-bootstrap'],
    queryFn: async () => {
      const response = await fetch('/bootstrap', { cache: 'no-store' });
      if (!response.ok) {
        throw new Error(`HTTP ${response.status}`);
      }
      return (await response.json()) as BootstrapPayload;
    },
    staleTime: Number.POSITIVE_INFINITY,
    gcTime: Number.POSITIVE_INFINITY,
    retry: 5,
    retryDelay: (attemptIndex) => Math.min(1000 * 2 ** attemptIndex, 10000),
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
