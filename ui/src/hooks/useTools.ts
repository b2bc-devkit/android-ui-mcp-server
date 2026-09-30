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
import { nativeClient } from '../nativeClient.js';
import type { Snapshot } from '../types.js';
import { debugLog } from '../utils/debugLog.js';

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
  const requestGenerationRef = useRef(0);

  // Fetch the full tool catalogue once on mount. The catalogue is static (it
  // only changes when the server binary is updated), so a single fetch is enough.
  useEffect(() => {
    let cancelled = false;
    void (async () => {
      debugLog('[useTools] fetching tool catalogue');
      try {
        const tools = await nativeClient.listTools();
        if (!cancelled) {
          debugLog(`[useTools] catalogue loaded: ${tools.length} tools`);
          setCatalogTools(tools);
        }
      } catch (error) {
        console.error('[useTools] failed to fetch tool catalogue:', error);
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
  // oxlint-disable-next-line react-hooks/exhaustive-deps
  useEffect(() => {
    setExpandedToolKeys((prev) => prev.filter((key) => knownToolNames.current.has(key)));
  }, [catalogTools, snapshot.activeTools]);

  // Clear MD cache when locale changes so descriptions are re-fetched in the new language
  useEffect(() => {
    if (prevLocaleRef.current !== activeLocale) {
      prevLocaleRef.current = activeLocale;
      setToolMdCache({});
      requestGenerationRef.current += 1;
      inFlightRef.current.clear();
    }
  }, [activeLocale]);

  // Fetch MD documentation for expanded tools that are not yet cached.
  // `undefined` means loading; `null` means that the MD file is unavailable.
  // The cache is intentionally a dependency: once a request resolves, the
  // effect re-runs, but `inFlightRef` prevents duplicate requests.
  const inFlightRef = useRef<Set<string>>(new Set());
  useEffect(() => {
    if (expandedToolKeys.length === 0) return;

    const toolsToFetch = expandedToolKeys.filter(
      (key) => toolMdCache[key] === undefined && !inFlightRef.current.has(key),
    );
    if (toolsToFetch.length === 0) return;

    const generation = requestGenerationRef.current;
    for (const key of toolsToFetch) inFlightRef.current.add(key);
    setToolMdCache((prev) => {
      const patch: Record<string, string | null> = {};
      for (const key of toolsToFetch) {
        if (prev[key] === undefined) patch[key] = null;
      }
      return { ...prev, ...patch };
    });

    for (const toolName of toolsToFetch) {
      void nativeClient
        .commandText('tools.docs', { name: toolName, locale: activeLocale })
        .catch((error) => {
          console.error(`[useTools] failed to fetch docs for '${toolName}':`, error);
          return null;
        })
        .then((content) => {
          inFlightRef.current.delete(toolName);
          if (generation !== requestGenerationRef.current) return;
          debugLog(`[useTools] docs fetched for '${toolName}' (${content?.length ?? 0} chars)`);
          setToolMdCache((prev) => ({ ...prev, [toolName]: content }));
        });
    }
  }, [expandedToolKeys, activeLocale, toolMdCache]);

  return {
    expandedToolKeys,
    setExpandedToolKeys,
    toolMdCache,
    catalogTools,
    expandedCollapsedToolKeys,
    setExpandedCollapsedToolKeys,
  };
}
