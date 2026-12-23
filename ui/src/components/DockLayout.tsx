/**
 * `DockLayout` — the resizable docked-workspace grid.
 *
 * Renders the section elements into five zones driven by the persisted
 * {@link DockLayout} map:
 *
 * ```text
 * ┌ strip ┬─ leftTop ────┬──────── center ────────┬─ rightTop ───┬ strip ┐
 * │       ├─ leftBottom ─┤   (stacked sections)   ├─ rightBottom ┤       │
 * └───────┴──────────────┴────────────────────────┴──────────────┴───────┘
 * ```
 *
 * - Each corner zone is a tabbed panel: at most one section is visible at a
 *   time (`.dock-tab`), opened, switched or hidden by the edge icon strips.
 *   Inactive tabs in an open panel stay mounted but hidden so tool windows
 *   keep their state.
 * - The center zone stacks its sections as vertically resizable panels —
 *   the classic preview-over-log split.
 * - Clicking the active strip icon hides only that tool island; left/right
 *   columns can still collapse to their edge icon strip by dragging the
 *   column separator to zero or through the command palette.
 *
 * Empty panels and columns are not rendered at all, so separators never
 * dangle.
 */

import type React from 'react';
import { useCallback, useEffect, useMemo } from 'react';
import { Group, Panel, Separator, usePanelRef } from 'react-resizable-panels';
import type {
  DockLayout as DockLayoutMap,
  DockPanelZone,
  DockSide,
} from './dock.js';
import { SECTION_ICONS, SECTION_TITLE_KEYS, useDock } from './dock.js';
import { DockStrip, type DockStripGroup } from './DockStrip.js';

/** Canonical section order — preserved inside each dock zone. */
export const SECTION_ORDER = [
  'sessions',
  'emulators',
  'wizard',
  'agents',
  'tools',
  'toolProgress',
  'setup',
  'about',
  'livePreview',
  'diagnostics',
] as const;

/** Props for the {@link DockLayout} component. */
export interface DockLayoutProps {
  /** Section elements keyed by section id (absent/null = not rendered). */
  elements: Record<string, React.ReactNode>;
  /** Section id → zone assignment. */
  layout: DockLayoutMap;
  /** Resolved active tab per panel zone (null = nothing to show). */
  activeTabs: Record<DockPanelZone, string | null>;
  /** Side columns currently collapsed to their edge icon strips. */
  collapsedColumns: ReadonlySet<DockSide>;
  /** Collapse a column (separator dragged to zero). */
  onColumnCollapse: (side: DockSide) => void;
  /** Icon-strip button click: (panel zone, sectionId). */
  onStripIconClick: (zone: DockPanelZone, id: string) => void;
  /** Per-section collapsed state — used to shrink tool panels to their 36px header strips. */
  collapsedSections: Readonly<Record<string, boolean>>;
  /** Translation function for strip button tooltips. */
  t: (key: string) => string;
}

/**
 * Imperatively syncs a resizable panel with its section's collapsed state.
 *
 * Every call is guarded and retried: react-resizable-panels derives panel
 * constraints in the group's *next* render, so right after a panel mounts
 * (e.g. a section dragged into a new zone) the imperative handle still throws
 * `Panel constraints not found`. Retrying on a short timer bridges that
 * registration window without ever crashing the tree.
 */
function useCollapseToStrip(
  panelRef: ReturnType<typeof usePanelRef>,
  collapsed: boolean,
): void {
  useEffect(() => {
    let cancelled = false;
    let timer = 0;
    const apply = () => {
      if (cancelled) return;
      const panel = panelRef.current;
      if (!panel) {
        timer = window.setTimeout(apply, 20);
        return;
      }
      try {
        if (collapsed) {
          if (!panel.isCollapsed()) panel.collapse();
        } else if (panel.isCollapsed()) {
          panel.expand();
        }
      } catch {
        // Panel not registered in its group yet — retry on the next tick.
        timer = window.setTimeout(apply, 20);
      }
    };
    apply();
    return () => {
      cancelled = true;
      window.clearTimeout(timer);
    };
  }, [collapsed, panelRef]);
}

/**
 * Renders a tabbed corner panel: every docked section stays mounted inside
 * a `.dock-tab`, only the active one is visible. During a dock drag the
 * panel draws its own drop overlay so the highlighted shape matches the
 * real panel rect exactly.
 */
function DockPanel({
  zone,
  ids,
  activeId,
  activeCollapsed,
  elements,
  className,
  minSize,
  defaultSize,
}: {
  zone: DockPanelZone;
  ids: string[];
  activeId: string | null;
  activeCollapsed: boolean;
  elements: Record<string, React.ReactNode>;
  className?: string;
  minSize?: string | number;
  defaultSize?: string | number;
}): React.ReactElement {
  const dock = useDock();
  const draggingId = dock?.draggingId ?? null;
  const isTarget = dock?.hoverZone === zone;
  const panelRef = usePanelRef();

  // A collapsed tool window is not just a hidden body inside a half-height
  // panel: the resizable panel itself shrinks to its 36px rounded header
  // strip, yielding the remaining space to the sibling panel.
  useCollapseToStrip(panelRef, activeCollapsed);

  return (
    <Panel
      className={`dock-panel dock-panel-${zone}${className ? ` ${className}` : ''}`}
      panelRef={panelRef}
      collapsible
      collapsedSize="36px"
      minSize={minSize}
      defaultSize={defaultSize}
    >
      {ids.map((id) => (
        <div key={id} className={`dock-tab${id === activeId ? ' is-active' : ''}`}>
          {elements[id]}
        </div>
      ))}
      {draggingId != null && (
        <div
          className={`dock-zone${isTarget ? ' is-target' : ''}`}
          data-dock-zone={zone}
          aria-hidden="true"
        />
      )}
    </Panel>
  );
}

/** Center-stack panel with the same collapse-to-header-strip behavior as
 * the corner tool panels. */
function CenterSectionPanel({
  id,
  className,
  collapsed,
  defaultSize,
  children,
}: {
  id: string;
  className: string;
  collapsed: boolean;
  defaultSize: string;
  children: React.ReactNode;
}): React.ReactElement {
  const panelRef = usePanelRef();
  useCollapseToStrip(panelRef, collapsed);

  return (
    <Panel
      id={`center-${id}`}
      className={className}
      panelRef={panelRef}
      collapsible
      collapsedSize="36px"
      minSize="15%"
      defaultSize={defaultSize}
    >
      {children}
    </Panel>
  );
}

/**
 * Renders the four-corner tabbed workspace around the center stack.
 *
 * @param props - The {@link DockLayoutProps} for the component.
 * @returns The pane layout element.
 */
export function DockLayout({
  elements,
  layout,
  activeTabs,
  collapsedColumns,
  collapsedSections,
  onColumnCollapse,
  onStripIconClick,
  t,
}: DockLayoutProps): React.ReactElement {
  const draggingId = useDock()?.draggingId ?? null;
  const zoneIds = (zone: string) =>
    SECTION_ORDER.filter((id) => layout[id] === zone && elements[id] != null);

  const leftTopIds = zoneIds('leftTop');
  const leftBottomIds = zoneIds('leftBottom');
  const rightTopIds = zoneIds('rightTop');
  const rightBottomIds = zoneIds('rightBottom');
  const centerIds = zoneIds('center');

  const leftIds = [...leftTopIds, ...leftBottomIds];
  const rightIds = [...rightTopIds, ...rightBottomIds];

  const leftCollapsed = collapsedColumns.has('left');
  const rightCollapsed = collapsedColumns.has('right');

  const leftTopOpen = leftTopIds.length > 0 && activeTabs.leftTop != null;
  const leftBottomOpen = leftBottomIds.length > 0 && activeTabs.leftBottom != null;
  const rightTopOpen = rightTopIds.length > 0 && activeTabs.rightTop != null;
  const rightBottomOpen = rightBottomIds.length > 0 && activeTabs.rightBottom != null;
  const leftHasOpenPanels = leftTopOpen || leftBottomOpen;
  const rightHasOpenPanels = rightTopOpen || rightBottomOpen;

  // Left column initial width: 300px on small windows, scaling up with the
  // window while leaving the central device stage dominant. Drag bounds below
  // stay fixed, so manual resizing behaves as before.
  const leftDefaultSize = useMemo(
    () => Math.min(Math.max(Math.round(window.innerWidth * 0.25), 300), 560),
    [],
  );

  // Collapse a column by dragging its separator to zero (IntelliJ hides the
  // tool windows when the edge is dragged shut).
  const leftPanelRef = usePanelRef();
  const rightPanelRef = usePanelRef();
  const onLeftResize = useCallback(() => {
    try {
      if (leftPanelRef.current?.isCollapsed()) onColumnCollapse('left');
    } catch {
      // Panel constraints not yet derived — the next resize event re-checks.
    }
  }, [leftPanelRef, onColumnCollapse]);
  const onRightResize = useCallback(() => {
    try {
      if (rightPanelRef.current?.isCollapsed()) onColumnCollapse('right');
    } catch {
      // Panel constraints not yet derived — the next resize event re-checks.
    }
  }, [rightPanelRef, onColumnCollapse]);

  // Strip tab groups: top panel icons at the strip's top, bottom panel's at
  // its bottom edge.
  const leftGroups = useMemo<DockStripGroup[]>(
    () => [
      { zone: 'leftTop', ids: leftTopIds, activeId: activeTabs.leftTop },
      { zone: 'leftBottom', ids: leftBottomIds, activeId: activeTabs.leftBottom },
    ],
    // oxlint-disable-next-line react-hooks/exhaustive-deps -- id arrays are rebuilt every render; they are the inputs themselves
    [layout, elements, activeTabs],
  );
  const rightGroups = useMemo<DockStripGroup[]>(
    () => [
      { zone: 'rightTop', ids: rightTopIds, activeId: activeTabs.rightTop },
      { zone: 'rightBottom', ids: rightBottomIds, activeId: activeTabs.rightBottom },
    ],
    // oxlint-disable-next-line react-hooks/exhaustive-deps -- id arrays are rebuilt every render; they are the inputs themselves
    [layout, elements, activeTabs],
  );

  const middle: React.ReactNode[] = [];
  if (leftHasOpenPanels && !leftCollapsed) {
    middle.push(
      <Panel
        key="left"
        className="pane-left"
        panelRef={leftPanelRef}
        collapsible
        collapsedSize={0}
        defaultSize={leftDefaultSize}
        minSize={240}
        maxSize={560}
        onResize={onLeftResize}
      >
        <Group orientation="vertical" className="pane-group">
          {leftTopOpen && (
            <DockPanel
              key="leftTop"
              zone="leftTop"
              ids={leftTopIds}
              activeId={activeTabs.leftTop}
              activeCollapsed={activeTabs.leftTop != null && !!collapsedSections[activeTabs.leftTop]}
              elements={elements}
              defaultSize="50%"
              minSize="15%"
            />
          )}
          {leftTopOpen && leftBottomOpen && (
            <Separator key="sep-leftTop" className="pane-separator" />
          )}
          {leftBottomOpen && (
            <DockPanel
              key="leftBottom"
              zone="leftBottom"
              ids={leftBottomIds}
              activeId={activeTabs.leftBottom}
              activeCollapsed={activeTabs.leftBottom != null && !!collapsedSections[activeTabs.leftBottom]}
              elements={elements}
              minSize="15%"
            />
          )}
        </Group>
      </Panel>,
      <Separator key="sep-left" className="pane-separator" />,
    );
  }
  middle.push(
    <Panel key="center" className="pane-right" minSize="30%">
      {centerIds.length > 0 ? (
        <Group orientation="vertical" className="pane-group">
          {centerIds.flatMap((id, i) => {
            const share = `${Math.round(100 / centerIds.length)}%`;
            const defaultSize =
              centerIds.length === 2 && id === 'livePreview'
                ? '60%'
                : centerIds.length === 2 && id === 'diagnostics'
                  ? '40%'
                  : share;
            const paneKind =
              id === 'livePreview' ? 'pane-preview' : id === 'diagnostics' ? 'pane-diagnostics' : '';
            const paneClass = `pane-center-section${paneKind ? ` ${paneKind}` : ''}`;
            return [
              i > 0 ? (
                <Separator key={`sep-${id}`} className="pane-separator" />
              ) : null,
              <CenterSectionPanel
                key={id}
                id={id}
                className={paneClass}
                collapsed={!!collapsedSections[id]}
                defaultSize={defaultSize}
              >
                {elements[id]}
              </CenterSectionPanel>,
            ];
          })}
        </Group>
      ) : (
        <div className="dock-empty-center" />
      )}
    </Panel>,
  );
  if (rightHasOpenPanels && !rightCollapsed) {
    middle.push(
      <Separator key="sep-right" className="pane-separator" />,
      <Panel
        key="right"
        className="dock-panel-right"
        panelRef={rightPanelRef}
        collapsible
        collapsedSize={0}
        defaultSize={420}
        minSize={280}
        maxSize="55%"
        onResize={onRightResize}
      >
        <Group orientation="vertical" className="pane-group">
          {rightTopOpen && (
            <DockPanel
              key="rightTop"
              zone="rightTop"
              ids={rightTopIds}
              activeId={activeTabs.rightTop}
              activeCollapsed={activeTabs.rightTop != null && !!collapsedSections[activeTabs.rightTop]}
              elements={elements}
              defaultSize="50%"
              minSize="15%"
            />
          )}
          {rightTopOpen && rightBottomOpen && (
            <Separator key="sep-rightTop" className="pane-separator" />
          )}
          {rightBottomOpen && (
            <DockPanel
              key="rightBottom"
              zone="rightBottom"
              ids={rightBottomIds}
              activeId={activeTabs.rightBottom}
              activeCollapsed={activeTabs.rightBottom != null && !!collapsedSections[activeTabs.rightBottom]}
              elements={elements}
              minSize="15%"
            />
          )}
        </Group>
      </Panel>,
    );
  }

  const panesClassName = [
    'dock-panes',
    leftIds.length > 0 ? 'has-left-strip' : '',
    rightIds.length > 0 ? 'has-right-strip' : '',
  ]
    .filter(Boolean)
    .join(' ');

  return (
    <div className="dock-middle">
      {leftIds.length > 0 && (
        <DockStrip
          side="left"
          groups={leftGroups}
          collapsed={leftCollapsed}
          onIconClick={onStripIconClick}
          t={t}
        />
      )}
      <div className={panesClassName}>
        <Group orientation="horizontal" className="pane-group">
          {middle}
        </Group>
      </div>
      {rightIds.length > 0 && (
        <DockStrip
          side="right"
          groups={rightGroups}
          collapsed={rightCollapsed}
          onIconClick={onStripIconClick}
          t={t}
        />
      )}
      {draggingId != null && (
        <div className="dock-drag-ghost" aria-hidden="true">
          {SECTION_ICONS[draggingId] ?? null}
          <span className="dock-drag-ghost-label">
            {t(SECTION_TITLE_KEYS[draggingId] ?? draggingId)}
          </span>
        </div>
      )}
    </div>
  );
}
