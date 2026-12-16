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
 * - Each corner zone is a tabbed panel: exactly one section is visible at a
 *   time (`.dock-tab`), switched by the edge icon strips. Inactive tabs stay
 *   mounted but hidden so tool windows keep their state.
 * - The center zone stacks its sections as vertically resizable panels —
 *   the classic preview-over-log split.
 * - Left/right columns collapse to their edge icon strip via the topbar
 *   toggle or by dragging the column separator to zero.
 *
 * Empty panels and columns are not rendered at all, so separators never
 * dangle.
 */

import type React from 'react';
import { useCallback, useMemo } from 'react';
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
  'wifiQuickConnect',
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
  /** Collapse a column (separator dragged to zero or topbar toggle). */
  onColumnCollapse: (side: DockSide) => void;
  /** Icon-strip button click: (panel zone, sectionId). */
  onStripIconClick: (zone: DockPanelZone, id: string) => void;
  /** Translation function for strip button tooltips. */
  t: (key: string) => string;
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
  elements,
  className,
  minSize,
  defaultSize,
}: {
  zone: DockPanelZone;
  ids: string[];
  activeId: string | null;
  elements: Record<string, React.ReactNode>;
  className?: string;
  minSize?: string | number;
  defaultSize?: string | number;
}): React.ReactElement {
  const dock = useDock();
  const draggingId = dock?.draggingId ?? null;
  const isTarget = dock?.hoverZone === zone;
  return (
    <Panel
      className={`dock-panel dock-panel-${zone}${className ? ` ${className}` : ''}`}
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

  // Left column initial width: 340px on small windows, scaling up with the
  // window so wide tool windows (live-preview tabs, the scrcpy stream
  // settings card) are not clipped when the app opens in fullscreen.
  // Drag bounds below stay fixed, so manual resizing behaves as before.
  const leftDefaultSize = useMemo(
    () => Math.min(Math.max(Math.round(window.innerWidth * 0.25), 340), 560),
    [],
  );

  // Collapse a column by dragging its separator to zero (IntelliJ hides the
  // tool windows when the edge is dragged shut).
  const leftPanelRef = usePanelRef();
  const rightPanelRef = usePanelRef();
  const onLeftResize = useCallback(() => {
    if (leftPanelRef.current?.isCollapsed()) onColumnCollapse('left');
  }, [leftPanelRef, onColumnCollapse]);
  const onRightResize = useCallback(() => {
    if (rightPanelRef.current?.isCollapsed()) onColumnCollapse('right');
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
  if (leftIds.length > 0 && !leftCollapsed) {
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
          {leftTopIds.length > 0 && (
            <DockPanel
              key="leftTop"
              zone="leftTop"
              ids={leftTopIds}
              activeId={activeTabs.leftTop}
              elements={elements}
              defaultSize="50%"
              minSize="15%"
            />
          )}
          {leftTopIds.length > 0 && leftBottomIds.length > 0 && (
            <Separator key="sep-leftTop" className="pane-separator" />
          )}
          {leftBottomIds.length > 0 && (
            <DockPanel
              key="leftBottom"
              zone="leftBottom"
              ids={leftBottomIds}
              activeId={activeTabs.leftBottom}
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
              <Panel key={id} className={paneClass} minSize="15%" defaultSize={defaultSize}>
                {elements[id]}
              </Panel>,
            ];
          })}
        </Group>
      ) : (
        <div className="dock-empty-center" />
      )}
    </Panel>,
  );
  if (rightIds.length > 0 && !rightCollapsed) {
    middle.push(
      <Separator key="sep-right" className="pane-separator" />,
      <Panel
        key="right"
        className="dock-panel-right"
        panelRef={rightPanelRef}
        collapsible
        collapsedSize={0}
        defaultSize={480}
        minSize={280}
        maxSize="55%"
        onResize={onRightResize}
      >
        <Group orientation="vertical" className="pane-group">
          {rightTopIds.length > 0 && (
            <DockPanel
              key="rightTop"
              zone="rightTop"
              ids={rightTopIds}
              activeId={activeTabs.rightTop}
              elements={elements}
              defaultSize="50%"
              minSize="15%"
            />
          )}
          {rightTopIds.length > 0 && rightBottomIds.length > 0 && (
            <Separator key="sep-rightTop" className="pane-separator" />
          )}
          {rightBottomIds.length > 0 && (
            <DockPanel
              key="rightBottom"
              zone="rightBottom"
              ids={rightBottomIds}
              activeId={activeTabs.rightBottom}
              elements={elements}
              minSize="15%"
            />
          )}
        </Group>
      </Panel>,
    );
  }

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
      <div className="dock-panes">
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
