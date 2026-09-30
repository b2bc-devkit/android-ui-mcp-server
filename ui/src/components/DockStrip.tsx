/**
 * `DockStrip` — the IntelliJ-style edge icon strip for a side dock zone.
 *
 * Always rendered at the outer edge of a zone that hosts sections: when the
 * zone is collapsed it is the only thing visible; when expanded it sits
 * alongside the section column. Each icon is one tool window — clicking it
 * expands a collapsed zone (and opens that section) or collapses an
 * expanded zone back to the strip, matching IntelliJ tool-window buttons.
 */

import type React from 'react';
import { useCallback } from 'react';
import { SECTION_ICONS, SECTION_TITLE_KEYS, type DockZone } from './dock.js';
import { IconButton } from './ui/IconButton.js';

/** Props for the {@link DockStrip} component. */
export interface DockStripProps {
  /** Which edge this strip belongs to (`left` | `right`). */
  zone: DockZone;
  /** Section ids docked in this zone, in canonical order. */
  ids: string[];
  /** Whether the zone is currently collapsed to the strip. */
  collapsed: boolean;
  /** Called with the strip's zone and the clicked section id. */
  onIconClick: (zone: DockZone, id: string) => void;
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
  zone,
  ids,
  collapsed,
  onIconClick,
  t,
}: DockStripProps): React.ReactElement {
  return (
    <div
      className={`dock-strip dock-strip-${zone}${collapsed ? ' is-collapsed' : ''}`}
      data-dock-strip={zone}
    >
      {ids.map((id) => (
        <StripIcon key={id} id={id} zone={zone} onIconClick={onIconClick} t={t} />
      ))}
    </div>
  );
}

/** A single tool-window icon button inside the edge strip. */
function StripIcon({
  id,
  zone,
  onIconClick,
  t,
}: {
  id: string;
  zone: DockZone;
  onIconClick: (zone: DockZone, id: string) => void;
  t: (key: string) => string;
}): React.ReactElement {
  const onClick = useCallback(() => onIconClick(zone, id), [zone, id, onIconClick]);
  return (
    <IconButton
      className="dock-strip-btn"
      icon={SECTION_ICONS[id]}
      title={t(SECTION_TITLE_KEYS[id] ?? id)}
      tooltipPlacement={zone === 'left' ? 'right' : 'left'}
      onClick={onClick}
      testId={`dock-strip-${id}`}
    />
  );
}
