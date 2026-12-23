/**
 * `useDockLayout` — owns the section → dock-zone assignment, the open tool
 * island per tabbed corner panel, the in-flight drag state, the collapsed
 * state of the left/right columns, and `localStorage` persistence of all of it.
 */

import type React from 'react';
import { useCallback, useEffect, useRef, useState } from 'react';
import type {
  DockHandlers,
  DockLayout,
  DockPanelZone,
  DockSide,
  DockZone,
} from '../components/dock.js';
import { isPanelZone, PANEL_ZONE_SIDE, PANEL_ZONES } from '../components/dock.js';

const STORAGE_KEY = 'dockLayout.v2';
const COLUMNS_STORAGE_KEY = 'dockCollapsedColumns.v1';
const TABS_STORAGE_KEY = 'dockActiveTabs.v1';

/**
 * Default layout: connect/sessions in the top-left panel, agent and tool
 * windows in the bottom-left, diagnostics top-right, emulators bottom-right
 * and the live preview in the center.
 */
const DEFAULT_DOCK: DockLayout = {
  sessions: 'leftTop',
  wizard: 'leftTop',
  agents: 'leftBottom',
  tools: 'leftBottom',
  toolProgress: 'leftBottom',
  setup: 'leftBottom',
  about: 'leftBottom',
  diagnostics: 'rightTop',
  emulators: 'rightBottom',
  livePreview: 'center',
};

const VALID_ZONES = new Set<DockZone>([...PANEL_ZONES, 'center']);
const VALID_PANEL_ZONES = new Set<DockPanelZone>(PANEL_ZONES);
const VALID_SIDES = new Set<DockSide>(['left', 'right']);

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
    return merged;
  } catch {
    return DEFAULT_DOCK;
  }
}

/** Loads persisted collapsed columns, dropping invalid entries. */
function loadPersistedColumns(): Set<DockSide> {
  try {
    const raw = window.localStorage.getItem(COLUMNS_STORAGE_KEY);
    if (!raw) return new Set();
    const parsed = JSON.parse(raw) as unknown;
    if (!Array.isArray(parsed)) return new Set();
    return new Set(parsed.filter((z): z is DockSide => VALID_SIDES.has(z as DockSide)));
  } catch {
    return new Set();
  }
}

/** Loads persisted per-panel active tabs, dropping invalid entries. */
function loadPersistedTabs(): Record<string, string | null> {
  try {
    const raw = window.localStorage.getItem(TABS_STORAGE_KEY);
    if (!raw) return {};
    const parsed = JSON.parse(raw) as Record<string, unknown>;
    const tabs: Record<string, string | null> = {};
    for (const [zone, id] of Object.entries(parsed)) {
      if (
        VALID_PANEL_ZONES.has(zone as DockPanelZone) &&
        (typeof id === 'string' || id === null)
      ) {
        tabs[zone] = id;
      }
    }
    return tabs;
  } catch {
    return {};
  }
}

export interface DockLayoutState extends DockHandlers {
  /** Section id → zone assignments (only for rendered sections). */
  layout: DockLayout;
  /** Side columns currently collapsed to their edge icon strips. */
  collapsedColumns: ReadonlySet<DockSide>;
  /** Persisted manual active-tab choice per panel zone (`null` = tool island hidden). */
  activeTabs: Record<string, string | null>;
  /** Remember which section a tabbed panel shows, or hide it with `null`. */
  setActiveTab: (zone: DockPanelZone, id: string | null) => void;
  /** Whether a side column is collapsed to its icon strip. */
  isColumnCollapsed: (side: DockSide) => boolean;
  /** Explicitly set a column's collapsed state. */
  setColumnCollapsed: (side: DockSide, collapsed: boolean) => void;
  /** Toggle a column between expanded panels and the collapsed icon strip. */
  toggleColumn: (side: DockSide) => void;
  /** True while every section sits in its default zone (no rearranges). */
  isDefaultLayout: boolean;
  /** Restore the default zone assignments, tabs and column states. */
  resetLayout: () => void;
}

/**
 * Dock layout state manager.
 *
 * @returns The {@link DockLayoutState} — layout map plus drag/drop handlers.
 */
export function useDockLayout(): DockLayoutState {
  const [layout, setLayout] = useState<DockLayout>(loadPersistedLayout);
  const [collapsedColumns, setCollapsedColumns] = useState<Set<DockSide>>(loadPersistedColumns);
  const [activeTabs, setActiveTabs] = useState<Record<string, string | null>>(loadPersistedTabs);
  const [draggingId, setDraggingId] = useState<string | null>(null);
  const [hoverZone, setHoverZone] = useState<DockZone | null>(null);
  const pendingRef = useRef<{
    id: string;
    pointerId: number;
    startX: number;
    startY: number;
    active: boolean;
  } | null>(null);

  useEffect(() => {
    try {
      window.localStorage.setItem(STORAGE_KEY, JSON.stringify(layout));
    } catch {
      // Storage full/unavailable — layout persists for this session only.
    }
  }, [layout]);

  useEffect(() => {
    try {
      window.localStorage.setItem(COLUMNS_STORAGE_KEY, JSON.stringify([...collapsedColumns]));
    } catch {
      // Storage full/unavailable — collapse state persists for this session only.
    }
  }, [collapsedColumns]);

  useEffect(() => {
    try {
      window.localStorage.setItem(TABS_STORAGE_KEY, JSON.stringify(activeTabs));
    } catch {
      // Storage full/unavailable — tab choices persist for this session only.
    }
  }, [activeTabs]);

  const moveTo = useCallback((id: string, zone: DockZone) => {
    console.log(`[dock] moveTo id=${id} zone=${zone}`);
    setLayout((prev) => (prev[id] === zone ? prev : { ...prev, [id]: zone }));
    setDraggingId(null);
  }, []);

  const setActiveTab = useCallback((zone: DockPanelZone, id: string | null) => {
    setActiveTabs((prev) => (prev[zone] === id ? prev : { ...prev, [zone]: id }));
  }, []);

  const isColumnCollapsed = useCallback(
    (side: DockSide) => collapsedColumns.has(side),
    [collapsedColumns],
  );

  const setColumnCollapsed = useCallback((side: DockSide, collapsed: boolean) => {
    setCollapsedColumns((prev) => {
      if (prev.has(side) === collapsed) return prev;
      const next = new Set(prev);
      if (collapsed) next.add(side);
      else next.delete(side);
      return next;
    });
  }, []);

  const toggleColumn = useCallback((side: DockSide) => {
    setCollapsedColumns((prev) => {
      const next = new Set(prev);
      if (next.has(side)) next.delete(side);
      else next.add(side);
      return next;
    });
  }, []);

  // "Rearranged" = a section lives outside its default zone. Collapsed
  // columns and tab choices don't count — the strip icons revert those.
  const isDefaultLayout = Object.entries(DEFAULT_DOCK).every(
    ([id, zone]) => layout[id] === zone,
  );

  const resetLayout = useCallback(() => {
    console.log('[dock] reset layout to defaults');
    setLayout(DEFAULT_DOCK);
    setActiveTabs({});
    setCollapsedColumns(new Set());
  }, []);

  // Resolves a screen point to a dock zone: a strip group (icon targets) or
  // a visible per-panel overlay zone first, then the whole pane area falls
  // back to 'center' so drops on separators/center content still land.
  const zoneAtPoint = useCallback((x: number, y: number): DockZone | null => {
    const el = document.elementFromPoint(x, y) as HTMLElement | null;
    if (el == null) return null;
    const hit = el.closest?.('[data-dock-group],[data-dock-zone]') as HTMLElement | null;
    if (hit != null) {
      const zone = (hit.getAttribute('data-dock-group') ??
        hit.getAttribute('data-dock-zone')) as DockZone;
      return VALID_ZONES.has(zone) ? zone : null;
    }
    return el.closest?.('.dock-panes') != null ? 'center' : null;
  }, []);

  // Pointer-event drag: WebView2 runs real HTML5 drags at the OLE level and
  // never dispatches dragenter/dragover/drop to the DOM, so docking uses
  // plain pointer events instead — they stream normally, give a CSS cursor
  // and live hover feedback. The pending ref tracks a pointerdown until it
  // either crosses the drag threshold (activates `draggingId`) or releases
  // as a plain click. Window listeners do the tracking so no pointer
  // capture is needed and normal clicks keep working.
  const beginPointerDrag = useCallback((id: string, e: React.PointerEvent<HTMLElement>) => {
    if (e.button !== 0 || pendingRef.current != null) return;
    e.preventDefault();
    pendingRef.current = {
      id,
      pointerId: e.pointerId,
      startX: e.clientX,
      startY: e.clientY,
      active: false,
    };
    console.log(`[dock] pointerdown id=${id}`);
  }, []);

  const finishDrag = useCallback(
    (id: string, x: number, y: number) => {
      const zone = zoneAtPoint(x, y);
      console.log(`[dock] drop @ ${Math.round(x)},${Math.round(y)} zone=${zone ?? 'null'} id=${id}`);
      if (zone != null) {
        moveTo(id, zone);
        if (isPanelZone(zone)) {
          setActiveTab(zone, id);
          setColumnCollapsed(PANEL_ZONE_SIDE[zone], false);
        }
      }
    },
    [zoneAtPoint, moveTo, setActiveTab, setColumnCollapsed],
  );

  useEffect(() => {
    const clearDrag = (cancelled: boolean) => {
      const p = pendingRef.current;
      if (p == null) return;
      pendingRef.current = null;
      if (p.active) {
        if (cancelled) console.log(`[dock] drag cancel id=${p.id}`);
        setHoverZone(null);
        setDraggingId(null);
      }
    };
    const onMove = (e: PointerEvent) => {
      const p = pendingRef.current;
      if (p == null || e.pointerId !== p.pointerId) return;
      if (!p.active) {
        if (Math.abs(e.clientX - p.startX) + Math.abs(e.clientY - p.startY) < 4) return;
        p.active = true;
        console.log(`[dock] drag start id=${p.id}`);
        document.documentElement.style.setProperty('--dock-drag-x', `${p.startX}px`);
        document.documentElement.style.setProperty('--dock-drag-y', `${p.startY}px`);
        setDraggingId(p.id);
      }
      document.documentElement.style.setProperty('--dock-drag-x', `${e.clientX}px`);
      document.documentElement.style.setProperty('--dock-drag-y', `${e.clientY}px`);
      const zone = zoneAtPoint(e.clientX, e.clientY);
      setHoverZone((prev) => (prev === zone ? prev : zone));
    };
    const onUp = (e: PointerEvent) => {
      const p = pendingRef.current;
      if (p == null || e.pointerId !== p.pointerId) return;
      if (p.active) {
        finishDrag(p.id, e.clientX, e.clientY);
        // The pointerup synthesizes a click on the common ancestor of the
        // down/up positions — eat it so a completed dock drag never toggles
        // a section header or strip tab as a side effect.
        const eat = (ev: Event) => {
          ev.stopPropagation();
          ev.preventDefault();
          document.removeEventListener('click', eat, true);
        };
        document.addEventListener('click', eat, true);
        window.setTimeout(() => document.removeEventListener('click', eat, true), 100);
      }
      clearDrag(false);
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') clearDrag(true);
    };
    const onCancel = () => clearDrag(true);
    window.addEventListener('pointermove', onMove);
    window.addEventListener('pointerup', onUp);
    window.addEventListener('pointercancel', onCancel);
    window.addEventListener('keydown', onKey);
    return () => {
      window.removeEventListener('pointermove', onMove);
      window.removeEventListener('pointerup', onUp);
      window.removeEventListener('pointercancel', onCancel);
      window.removeEventListener('keydown', onKey);
    };
  }, [zoneAtPoint, finishDrag]);

  // The CSS `move` cursor is the four-direction arrow — applied globally
  // while a drag is active so it is consistent over every target.
  useEffect(() => {
    document.documentElement.classList.toggle('dock-drag-active', draggingId != null);
    if (draggingId == null) {
      document.documentElement.style.removeProperty('--dock-drag-x');
      document.documentElement.style.removeProperty('--dock-drag-y');
    }
    return () => document.documentElement.classList.remove('dock-drag-active');
  }, [draggingId]);

  return {
    layout,
    collapsedColumns,
    activeTabs,
    setActiveTab,
    draggingId,
    hoverZone,
    beginPointerDrag,
    moveTo,
    isColumnCollapsed,
    setColumnCollapsed,
    toggleColumn,
    isDefaultLayout,
    resetLayout,
  };
}
