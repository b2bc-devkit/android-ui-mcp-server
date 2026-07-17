/**
 * @file Hook managing tool-related UI state for the admin UI.
 *
 * Tracks which tool panels are expanded, caches fetched markdown
 * documentation per tool, fetches the full tool catalogue from `/tools`
 * (all 82 tools, not just active ones), and exposes a separate set of keys
 * for collapsed-tool expansion. MD documentation is fetched on demand
 * whenever a tool panel is expanded and re-fetched when the active
 * locale changes.
 */

import { useEffect, useRef, useState } from 'react';
import type { Snapshot } from '../types.js';

/** A catalogue entry for a tool (name + description), from `GET /tools`. */
export interface CatalogTool {
  name: string;
  description: string;
}

/**
 * Manage tool expansion state, markdown documentation cache, the full tool
 * catalogue, and collapsed-tool expansion keys.
 *
 * @param snapshot - The latest diagnostic snapshot from the server.
 * @param activeLocale - The currently selected locale code.
 * @returns The expanded tool keys, their setter, the markdown cache,
 *          the full tool catalogue, and the collapsed-tool expansion keys.
 */
export function useTools(
  snapshot: Snapshot,
  activeLocale: string,
): {
  expandedToolKeys: string[];
  setExpandedToolKeys: React.Dispatch<React.SetStateAction<string[]>>;
  toolMdCache: Record<string, string | null>;
  catalogTools: CatalogTool[];
  expandedCollapsedToolKeys: string[];
  setExpandedCollapsedToolKeys: React.Dispatch<React.SetStateAction<string[]>>;
} {
  const [expandedToolKeys, setExpandedToolKeys] = useState<string[]>([]);
  const [toolMdCache, setToolMdCache] = useState<Record<string, string | null>>({});
  const [catalogTools, setCatalogTools] = useState<CatalogTool[]>([]);
  const [expandedCollapsedToolKeys, setExpandedCollapsedToolKeys] = useState<string[]>([]);

  const prevLocaleRef = useRef(activeLocale);
  const pendingRequestsRef = useRef<Record<string, Promise<string | null | undefined>>>({});

  // Fetch the full tool catalogue once on mount. The catalogue is static (it
  // only changes when the server binary is updated), so a single fetch is enough.
  useEffect(() => {
    let cancelled = false;
    void (async () => {
      try {
        const res = await fetch('/tools', { cache: 'no-store' });
        if (!res.ok) return;
        const data = (await res.json()) as { success?: boolean; tools?: CatalogTool[] };
        if (!cancelled && Array.isArray(data.tools)) {
          setCatalogTools(data.tools);
        }
      } catch {
        // best-effort — the tools section will fall back to active tools only
      }
    })();
    return () => {
      cancelled = true;
    };
  }, []);

  // Build the set of known tool names (catalogue ∪ active) for cleanup.
  const knownToolNames = useRef<Set<string>>(new Set());
  useEffect(() => {
    const names = new Set<string>();
    for (const t of catalogTools) names.add(t.name);
    for (const t of snapshot.activeTools) names.add(t.name);
    knownToolNames.current = names;
  }, [catalogTools, snapshot.activeTools]);

  // Clean up expandedToolKeys when tools are no longer known.
  // `knownToolNames` is a ref updated by the effect above; we re-run this
  // cleanup whenever the catalogue or active tools change.
  // biome-ignore lint/correctness/useExhaustiveDependencies: knownToolNames is a ref updated by the effect above; both triggers are needed to re-run cleanup after the ref is updated.
  useEffect(() => {
    setExpandedToolKeys((prev) => prev.filter((key) => knownToolNames.current.has(key)));
  }, [catalogTools, snapshot.activeTools]);

  // Clear MD cache when locale changes so descriptions are re-fetched in the new language
  useEffect(() => {
    if (prevLocaleRef.current !== activeLocale) {
      prevLocaleRef.current = activeLocale;
      setToolMdCache({});
      pendingRequestsRef.current = {};
      inFlightRef.current.clear();
    }
  }, [activeLocale]);

  // Fetch MD documentation for expanded tools that are not yet cached.
  // Keys with `undefined` are pending; keys with `null` are loading or failed.
  //
  // IMPORTANT: This effect must NOT depend on `toolMdCache`. Including it
  // causes an infinite loop: the effect sets `toolMdCache[key] = null` →
  // `toolMdCache` changes → effect re-runs → cleanup aborts the fetch →
  // catch handler deletes the cache entry → `toolMdCache` changes → effect
  // re-runs → new fetch starts → repeat forever (visible as UI flickering).
  // Instead, we use a ref to track which keys are already in-flight.
  const inFlightRef = useRef<Set<string>>(new Set());
  // biome-ignore lint/correctness/useExhaustiveDependencies: toolMdCache is intentionally excluded — including it causes an infinite loop (effect updates toolMdCache → retrigger → abort → delete entry → retrigger)
  useEffect(() => {
    if (expandedToolKeys.length === 0) return;

    // Find tools that need fetching: expanded, not in cache, and not in-flight.
    const toolsToFetch = expandedToolKeys.filter(
      (key) => toolMdCache[key] === undefined && !inFlightRef.current.has(key),
    );
    if (toolsToFetch.length === 0) return;

    // Mark as in-flight immediately to avoid duplicate requests
    for (const key of toolsToFetch) {
      inFlightRef.current.add(key);
    }
    setToolMdCache((prev) => {
      const patch: Record<string, string | null> = {};
      for (const key of toolsToFetch) {
        if (prev[key] === undefined) patch[key] = null;
      }
      return { ...prev, ...patch };
    });

    for (const toolName of toolsToFetch) {
      if (pendingRequestsRef.current[toolName] !== undefined) {
        continue;
      }

      const promise = fetch(
        `/tools/${encodeURIComponent(toolName)}/docs?locale=${encodeURIComponent(activeLocale)}`,
      )
        .then((r) => {
          if (r.status === 404) return null;
          if (!r.ok) throw new Error('Transient error');
          return r.text();
        })
        .catch(() => undefined);

      pendingRequestsRef.current[toolName] = promise;

      void promise.then((content) => {
        inFlightRef.current.delete(toolName);
        if (content !== undefined) {
          setToolMdCache((prev) => ({ ...prev, [toolName]: content }));
        } else {
          setToolMdCache((prev) => {
            const copy = { ...prev };
            delete copy[toolName];
            return copy;
          });
        }
        delete pendingRequestsRef.current[toolName];
      });
    }
  }, [expandedToolKeys, activeLocale]);

  return {
    expandedToolKeys,
    setExpandedToolKeys,
    toolMdCache,
    catalogTools,
    expandedCollapsedToolKeys,
    setExpandedCollapsedToolKeys,
  };
}
