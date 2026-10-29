/**
 * `useDockLayout` — owns the section → dock-zone assignment, the in-flight
 * drag state, and `localStorage` persistence of the user's layout.
 */

import type React from 'react';
import { useCallback, useEffect, useState } from 'react';
import type { DockHandlers, DockLayout, DockZone } from '../components/dock.js';

const STORAGE_KEY = 'dockLayout.v1';
const ZONES_STORAGE_KEY = 'dockCollapsedZones.v1';

/** Default layout: tool windows on the left, preview centered, log right. */
const DEFAULT_DOCK: DockLayout = {
  sessions: 'left',
  wifiQuickConnect: 'left',
  emulators: 'left',
  wizard: 'left',
  agents: 'left',
  tools: 'left',
  toolProgress: 'left',
  setup: 'left',
  about: 'left',
  livePreview: 'center',
  diagnostics: 'right',
};

/** The previous default: the console used to sit in `center`. A persisted
 * layout matching this exactly means the user never rearranged sections,
 * so it upgrades to {@link DEFAULT_DOCK} instead of keeping the console
 * in the center. */
const LEGACY_DEFAULT_DOCK: DockLayout = { ...DEFAULT_DOCK, diagnostics: 'center' };

const VALID_ZONES = new Set<DockZone>(['left', 'right', 'top', 'bottom', 'center']);

/** Loads the persisted layout, dropping unknown ids/zones defensively. */
function loadPersistedLayout(): DockLayout {
  try {
    const raw = window.localStorage.getItem(STORAGE_KEY);
    if (!raw) return DEFAULT_DOCK;
    const parsed = JSON.parse(raw) as Record<string, unknown>;
    const merged: DockLayout = { ...DEFAULT_DOCK };
    for (const [id, zone] of Object.entries(parsed)) {
      if (id in DEFAULT_DOCK && VALID_ZONES.has(zone as DockZone)) {
        merged[id] = zone as DockZone;
      }
    }
    const isLegacyDefault = (Object.keys(merged) as (keyof DockLayout)[]).every(
      (id) => merged[id] === LEGACY_DEFAULT_DOCK[id],
    );
    return isLegacyDefault ? { ...DEFAULT_DOCK } : merged;
  } catch {
    return DEFAULT_DOCK;
  }
}

/** Loads persisted collapsed zones, dropping invalid entries. */
function loadPersistedZones(): Set<DockZone> {
  try {
    const raw = window.localStorage.getItem(ZONES_STORAGE_KEY);
    if (!raw) return new Set();
    const parsed = JSON.parse(raw) as unknown;
    if (!Array.isArray(parsed)) return new Set();
    return new Set(parsed.filter((z): z is DockZone => VALID_ZONES.has(z as DockZone)));
  } catch {
    return new Set();
  }
}

export interface DockLayoutState extends DockHandlers {
  /** Section id → zone assignments (only for rendered sections). */
  layout: DockLayout;
  /** Zones currently collapsed to their edge icon strip. */
  collapsedZones: ReadonlySet<DockZone>;
  /** Whether a zone is collapsed to its icon strip. */
  isZoneCollapsed: (zone: DockZone) => boolean;
  /** Explicitly set a zone's collapsed state. */
  setZoneCollapsed: (zone: DockZone, collapsed: boolean) => void;
  /** Toggle a zone between expanded column and collapsed icon strip. */
  toggleZone: (zone: DockZone) => void;
}

/**
 * Dock layout state manager.
 *
 * @returns The {@link DockLayoutState} — layout map plus drag/drop handlers.
 */
export function useDockLayout(): DockLayoutState {
  const [layout, setLayout] = useState<DockLayout>(loadPersistedLayout);
  const [collapsedZones, setCollapsedZones] = useState<Set<DockZone>>(loadPersistedZones);
  const [draggingId, setDraggingId] = useState<string | null>(null);

  useEffect(() => {
    try {
      window.localStorage.setItem(STORAGE_KEY, JSON.stringify(layout));
    } catch {
      // Storage full/unavailable — layout persists for this session only.
    }
  }, [layout]);

  useEffect(() => {
    try {
      window.localStorage.setItem(ZONES_STORAGE_KEY, JSON.stringify([...collapsedZones]));
    } catch {
      // Storage full/unavailable — collapse state persists for this session only.
    }
  }, [collapsedZones]);

  const startDrag = useCallback((id: string, e: React.DragEvent<HTMLElement>) => {
    try {
      e.dataTransfer.setData('text/plain', id);
      e.dataTransfer.effectAllowed = 'move';
    } catch {
      // Synthetic drag events (tests, a11y tooling) may not carry a usable
      // DataTransfer — the drag state itself lives in React state anyway.
    }
    setDraggingId(id);
  }, []);

  const endDrag = useCallback(() => {
    setDraggingId(null);
  }, []);

  const moveTo = useCallback((id: string, zone: DockZone) => {
    setLayout((prev) => (prev[id] === zone ? prev : { ...prev, [id]: zone }));
    setDraggingId(null);
  }, []);

  const isZoneCollapsed = useCallback(
    (zone: DockZone) => collapsedZones.has(zone),
    [collapsedZones],
  );

  const setZoneCollapsed = useCallback((zone: DockZone, collapsed: boolean) => {
    setCollapsedZones((prev) => {
      const next = new Set(prev);
      if (collapsed) next.add(zone);
      else next.delete(zone);
      return next;
    });
  }, []);

  const toggleZone = useCallback((zone: DockZone) => {
    setCollapsedZones((prev) => {
      const next = new Set(prev);
      if (next.has(zone)) next.delete(zone);
      else next.add(zone);
      return next;
    });
  }, []);

  return {
    layout,
    collapsedZones,
    draggingId,
    startDrag,
    endDrag,
    moveTo,
    isZoneCollapsed,
    setZoneCollapsed,
    toggleZone,
  };
}
