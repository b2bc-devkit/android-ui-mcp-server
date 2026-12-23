/**
 * `DockStrip` — the IntelliJ-style edge icon strip for a side dock column.
 *
 * Always rendered at the outer edge of a column that hosts sections: when
 * the column is collapsed it is the only thing visible; when expanded it
 * sits alongside the two tabbed panels. Icons are grouped per panel — the
 * top panel's icons at the top of the strip, the bottom panel's pushed to
 * the bottom — and each icon acts as that tool island's visibility toggle:
 * clicking it opens/switches to the island, while clicking the active icon
 * hides only that island (collapsed columns first expand).
 *
 * During a dock drag every other panel's group appends a dashed drop slot
 * after its last icon and the whole group is a drop target — hovering its
 * icons lights the slot, releasing drops the section into that panel as
 * its active tab. Drops resolve via `elementFromPoint` in the dock hook
 * (pointer drags never fire `drop` handlers on the target itself).
 */

import type React from 'react';
import { useCallback } from 'react';
import {
  SECTION_ICONS,
  SECTION_TITLE_KEYS,
  useDock,
  type DockPanelZone,
  type DockSide,
} from './dock.js';
import { IconButton } from './ui/IconButton.js';

/** One tab group inside a strip: a panel zone, its sections, its active tab. */
export interface DockStripGroup {
  /** Panel zone this group switches tabs for. */
  zone: DockPanelZone;
  /** Section ids docked in the panel, in canonical order. */
  ids: string[];
  /** The panel's currently visible section (`null` when empty or hidden). */
  activeId: string | null;
}

/** Props for the {@link DockStrip} component. */
export interface DockStripProps {
  /** Which edge this strip belongs to (`left` | `right`). */
  side: DockSide;
  /** Tab groups: the column's top panel first, bottom panel second. */
  groups: DockStripGroup[];
  /** Whether the column is currently collapsed to the strip. */
  collapsed: boolean;
  /** Called with the tab's panel zone and section id on icon click. */
  onIconClick: (zone: DockPanelZone, id: string) => void;
  /** Translation function for button tooltips. */
  t: (key: string) => string;
}

/**
 * Renders the vertical edge icon strip.
 *
 * @param props - The {@link DockStripProps} for the component.
 * @returns The strip element.
 */
export function DockStrip({
  side,
  groups,
  collapsed,
  onIconClick,
  t,
}: DockStripProps): React.ReactElement {
  const dock = useDock();
  const draggingId = dock?.draggingId ?? null;
  const hoverZone = dock?.hoverZone ?? null;
  const [topGroup, bottomGroup] = groups;

  const renderGroup = (group: DockStripGroup | undefined) => {
    if (group == null) return null;
    // While another panel's section is dragged, this group is a drop
    // target — the appended slot is the visual affordance and lights when
    // the pointer is anywhere over the group.
    const accepts = draggingId != null && !group.ids.includes(draggingId);
    return (
      <span className="dock-strip-group" data-dock-group={group.zone}>
        {group.ids.map((id) => (
          <StripIcon
            key={id}
            id={id}
            zone={group.zone}
            active={!collapsed && group.activeId === id}
            onIconClick={onIconClick}
            t={t}
            tooltipPlacement={side === 'left' ? 'right' : 'left'}
          />
        ))}
        {accepts && (
          <span
            className={`dock-strip-slot${hoverZone === group.zone ? ' is-target' : ''}`}
            data-dock-slot={group.zone}
          />
        )}
      </span>
    );
  };

  return (
    <div
      className={`dock-strip dock-strip-${side}${collapsed ? ' is-collapsed' : ''}`}
      data-dock-strip={side}
    >
      {renderGroup(topGroup)}
      <span className="dock-strip-spacer" />
      {renderGroup(bottomGroup)}
    </div>
  );
}

/** A single tool-window tab button inside the edge strip. */
function StripIcon({
  id,
  zone,
  active,
  onIconClick,
  t,
  tooltipPlacement,
}: {
  id: string;
  zone: DockPanelZone;
  active: boolean;
  onIconClick: (zone: DockPanelZone, id: string) => void;
  t: (key: string) => string;
  tooltipPlacement: 'left' | 'right';
}): React.ReactElement {
  const dock = useDock();
  const dockable = dock != null;
  const onClick = useCallback(() => onIconClick(zone, id), [zone, id, onIconClick]);
  // The drag handle wraps the antd button in a plain span (like the tool
  // window title): pointerdown arms the dock drag while a release inside
  // the threshold stays a plain click on the button.
  return (
    <span
      className="dock-strip-drag"
      onPointerDown={dockable ? (e) => dock.beginPointerDrag(id, e) : undefined}
    >
      <IconButton
        className={`dock-strip-btn${active ? ' is-active' : ''}${dock?.draggingId === id ? ' is-dragging' : ''}`}
        icon={SECTION_ICONS[id]}
        title={t(SECTION_TITLE_KEYS[id] ?? id)}
        tooltipPlacement={tooltipPlacement}
        onClick={onClick}
        testId={`dock-strip-${id}`}
      />
    </span>
  );
}
