/**
 * @file Hook managing tool-related UI state for the admin UI.
 *
 * Tracks which tool panels are expanded, caches fetched markdown
 * documentation per tool, and exposes a separate set of keys for
 * collapsed-tool expansion. MD documentation is fetched on demand
 * whenever a tool panel is expanded and re-fetched when the active
 * locale changes.
 */

import { useEffect, useRef, useState } from 'react';
import type { Snapshot } from '../types.js';

/**
 * Manage tool expansion state, markdown documentation cache, and
 * collapsed-tool expansion keys.
 *
 * @param snapshot - The latest diagnostic snapshot from the server.
 * @param activeLocale - The currently selected locale code.
 * @returns The expanded tool keys, their setter, the markdown cache,
 *          and the collapsed-tool expansion keys with their setter.
 */
export function useTools(
  snapshot: Snapshot,
  activeLocale: string,
): {
  expandedToolKeys: string[];
  setExpandedToolKeys: React.Dispatch<React.SetStateAction<string[]>>;
  toolMdCache: Record<string, string | null>;
  expandedCollapsedToolKeys: string[];
  setExpandedCollapsedToolKeys: React.Dispatch<React.SetStateAction<string[]>>;
} {
  const [expandedToolKeys, setExpandedToolKeys] = useState<string[]>([]);
  const [toolMdCache, setToolMdCache] = useState<Record<string, string | null>>({});
  const [expandedCollapsedToolKeys, setExpandedCollapsedToolKeys] = useState<string[]>([]);

  const prevLocaleRef = useRef(activeLocale);
  const pendingRequestsRef = useRef<Record<string, Promise<string | null | undefined>>>({});

  // Clean up expandedToolKeys when tools are removed from the snapshot
  useEffect(() => {
    setExpandedToolKeys((prev) =>
      prev.filter((key) => snapshot.activeTools.some((tool) => tool.name === key)),
    );
  }, [snapshot.activeTools]);

  // Clear MD cache when locale changes so descriptions are re-fetched in the new language
  useEffect(() => {
    if (prevLocaleRef.current !== activeLocale) {
      prevLocaleRef.current = activeLocale;
      setToolMdCache({});
      pendingRequestsRef.current = {};
    }
  }, [activeLocale]);

  // Fetch MD documentation for expanded tools that are not yet cached.
  // Keys with `undefined` are pending; keys with `null` are loading or failed.
  useEffect(() => {
    const toolsToFetch = expandedToolKeys.filter((key) => toolMdCache[key] === undefined);
    if (toolsToFetch.length === 0) return;

    // Mark as in-flight immediately to avoid duplicate requests
    setToolMdCache((prev) => {
      const patch: Record<string, string | null> = {};
      for (const key of toolsToFetch) {
        if (prev[key] === undefined) patch[key] = null;
      }
      return { ...prev, ...patch };
    });

    const abortControllers = new Map<string, AbortController>();

    for (const toolName of toolsToFetch) {
      if (pendingRequestsRef.current[toolName] !== undefined) {
        continue;
      }

      const abortController = new AbortController();
      abortControllers.set(toolName, abortController);

      const promise = fetch(
        `/tools/${encodeURIComponent(toolName)}/docs?locale=${encodeURIComponent(activeLocale)}`,
        { signal: abortController.signal },
      )
        .then((r) => {
          if (r.status === 404) return null;
          if (!r.ok) throw new Error('Transient error');
          return r.text();
        })
        .catch((error) => {
          if (error instanceof DOMException && error.name === 'AbortError') return undefined;
          return undefined;
        });

      pendingRequestsRef.current[toolName] = promise;

      void promise.then((content) => {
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

    return () => {
      for (const [, controller] of abortControllers) {
        controller.abort();
      }
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [expandedToolKeys, toolMdCache, activeLocale]);

  return {
    expandedToolKeys,
    setExpandedToolKeys,
    toolMdCache,
    expandedCollapsedToolKeys,
    setExpandedCollapsedToolKeys,
  };
}
