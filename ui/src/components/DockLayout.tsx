/**
 * `DockLayout` — the resizable docked-workspace grid.
 *
 * Renders the section elements into five zones driven by the persisted
 * {@link DockLayout} map:
 *
 * ```text
 * ┌─────────────────── top row ───────────────────┐
 * │ left column │    center stack   │ right col.  │
 * └────────────────── bottom row ─────────────────┘
 * ```
 *
 * - Left/right zones are vertical scroll columns (`dock-column`) inside a
 *   resizable `Panel`; the left one is additionally collapsible via the
 *   topbar toggle (`panelRef` + `collapsible`).
 * - Top/bottom zones are horizontal strips (`dock-row`) of equal-width
 *   section slots; each section body scrolls internally.
 * - The center zone stacks its sections as vertically resizable panels —
 *   the classic preview-over-logcat split is the default arrangement.
 *
 * Empty zones are not rendered at all, so separators never dangle.
 */

import type React from 'react';
import { useCallback } from 'react';
import { Group, Panel, Separator, usePanelRef } from 'react-resizable-panels';
import type { DockLayout as DockLayoutMap, DockZone } from './dock.js';
import { DockStrip } from './DockStrip.js';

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
  /** Zones currently collapsed to their edge icon strip. */
  collapsedZones: ReadonlySet<DockZone>;
  /** Collapse a zone (separator dragged to zero or topbar toggle). */
  onZoneCollapse: (zone: DockZone) => void;
  /** Icon-strip button click: (zone, sectionId). */
  onStripIconClick: (zone: DockZone, id: string) => void;
  /** Translation function for strip button tooltips. */
  t: (key: string) => string;
}

/** Renders a vertical scroll column of docked sections. */
function DockColumn({ children }: { children: React.ReactNode }): React.ReactElement {
  return <div className="pane-left-scroll dock-column">{children}</div>;
}

/** Renders a horizontal strip of docked sections. */
function DockRow({ children }: { children: React.ReactNode }): React.ReactElement {
  return <div className="dock-row">{children}</div>;
}

/**
 * Renders the five-zone docked workspace.
 *
 * @param props - The {@link DockLayoutProps} for the component.
 * @returns The pane layout element.
 */
export function DockLayout({
  elements,
  layout,
  collapsedZones,
  onZoneCollapse,
  onStripIconClick,
  t,
}: DockLayoutProps): React.ReactElement {
  const zoneIds = (zone: string) =>
    SECTION_ORDER.filter((id) => layout[id] === zone && elements[id] != null);

  const leftIds = zoneIds('left');
  const rightIds = zoneIds('right');
  const topIds = zoneIds('top');
  const bottomIds = zoneIds('bottom');
  const centerIds = zoneIds('center');

  const leftCollapsed = collapsedZones.has('left');
  const rightCollapsed = collapsedZones.has('right');

  // Collapse a zone by dragging its separator to zero (IntelliJ hides the
  // tool window when its edge is dragged shut).
  const leftPanelRef = usePanelRef();
  const rightPanelRef = usePanelRef();
  const onLeftResize = useCallback(() => {
    if (leftPanelRef.current?.isCollapsed()) onZoneCollapse('left');
  }, [leftPanelRef, onZoneCollapse]);
  const onRightResize = useCallback(() => {
    if (rightPanelRef.current?.isCollapsed()) onZoneCollapse('right');
  }, [rightPanelRef, onZoneCollapse]);

  // Middle row: [left strip] [left column?] | center | [right column?] [right strip]
  const middle: React.ReactNode[] = [];
  if (leftIds.length > 0 && !leftCollapsed) {
    middle.push(
      <Panel
        key="left"
        className="pane-left"
        panelRef={leftPanelRef}
        collapsible
        collapsedSize={0}
        defaultSize={340}
        minSize={240}
        maxSize={560}
        onResize={onLeftResize}
      >
        <DockColumn>{leftIds.map((id) => elements[id])}</DockColumn>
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
            const paneClass =
              id === 'livePreview' ? 'pane-preview' : id === 'diagnostics' ? 'pane-diagnostics' : '';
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
        <DockColumn>{rightIds.map((id) => elements[id])}</DockColumn>
      </Panel>,
    );
  }

  // Outer stack: [top row?] / middle / [bottom row?]
  const outer: React.ReactNode[] = [];
  if (topIds.length > 0) {
    outer.push(
      <Panel key="top" className="dock-panel-edge dock-panel-top" defaultSize={200} minSize={120} maxSize="60%">
        <DockRow>{topIds.map((id) => elements[id])}</DockRow>
      </Panel>,
      <Separator key="sep-top" className="pane-separator" />,
    );
  }
  outer.push(
    <Panel key="middle">
      <div className="dock-middle">
        {leftIds.length > 0 && (
          <DockStrip
            zone="left"
            ids={leftIds}
            collapsed={leftCollapsed}
            onIconClick={onStripIconClick}
            t={t}
          />
        )}
        <Group orientation="horizontal" className="pane-group">
          {middle}
        </Group>
        {rightIds.length > 0 && (
          <DockStrip
            zone="right"
            ids={rightIds}
            collapsed={rightCollapsed}
            onIconClick={onStripIconClick}
            t={t}
          />
        )}
      </div>
    </Panel>,
  );
  if (bottomIds.length > 0) {
    outer.push(
      <Separator key="sep-bottom" className="pane-separator" />,
      <Panel key="bottom" className="dock-panel-edge dock-panel-bottom" defaultSize={200} minSize={120} maxSize="60%">
        <DockRow>{bottomIds.map((id) => elements[id])}</DockRow>
      </Panel>,
    );
  }

  return (
    <Group orientation="vertical" className="pane-group">
      {outer}
    </Group>
  );
}
