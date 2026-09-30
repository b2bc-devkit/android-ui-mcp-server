/**
 * `DockOverlay` — IntelliJ-style edge drop targets shown while a tool window
 * is being dragged. Covers `.app-body` and highlights the hovered zone.
 */

import type React from 'react';
import { useCallback, useState } from 'react';
import type { DockZone } from './dock.js';

const ZONES: DockZone[] = ['left', 'right', 'top', 'bottom', 'center'];

/**
 * Edge drop-zone overlay rendered during a dock drag.
 *
 * @param onDrop - Called with the zone the section was dropped onto.
 */
export function DockOverlay({
  onDrop,
}: {
  onDrop: (zone: DockZone) => void;
}): React.ReactElement {
  const [hovered, setHovered] = useState<DockZone | null>(null);

  const allow = useCallback((zone: DockZone) => {
    return (e: React.DragEvent<HTMLDivElement>) => {
      e.preventDefault();
      e.dataTransfer.dropEffect = 'move';
      setHovered(zone);
    };
  }, []);

  const drop = useCallback(
    (zone: DockZone) => {
      return (e: React.DragEvent<HTMLDivElement>) => {
        e.preventDefault();
        setHovered(null);
        onDrop(zone);
      };
    },
    [onDrop],
  );

  return (
    <div className="dock-overlay" aria-hidden="true">
      {ZONES.map((zone) => (
        <div
          key={zone}
          data-dock-zone={zone}
          className={`dock-zone dock-zone-${zone}${hovered === zone ? ' is-target' : ''}`}
          onDragOver={allow(zone)}
          onDragEnter={allow(zone)}
          onDragLeave={() => setHovered((h) => (h === zone ? null : h))}
          onDrop={drop(zone)}
        />
      ))}
    </div>
  );
}
