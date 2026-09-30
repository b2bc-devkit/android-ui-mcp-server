/**
 * `useStableArray` — referential stability for snapshot arrays.
 *
 * Every backend snapshot push produces fresh array identities even when the
 * content is unchanged, which would re-render memoized sections on every
 * push. This hook returns the previous reference when the JSON content is
 * identical, so `React.memo` and `useMemo` bail out correctly.
 */

import { useMemo, useRef } from 'react';

/**
 * Return the same array reference across renders while its content is equal.
 *
 * @param items - The array to stabilize.
 * @returns The previous reference when content is unchanged, else `items`.
 */
export function useStableArray<T>(items: T[]): T[] {
  const ref = useRef<{ json: string; items: T[] } | null>(null);
  // Stringify only when the array identity changes (per snapshot event) —
  // not on every render, which fires once per log-frame flush.
  const json = useMemo(() => JSON.stringify(items), [items]);
  if (ref.current === null || ref.current.json !== json) {
    ref.current = { json, items };
  }
  return ref.current.items;
}
