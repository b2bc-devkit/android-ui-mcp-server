/**
 * Docking infrastructure — IntelliJ-style drag & drop of tool windows
 * between the four corner panels and the center area.
 *
 * Each side column holds two tabbed panels (`leftTop` / `leftBottom`,
 * `rightTop` / `rightBottom`); at most one section is visible per panel and
 * the edge icon strips open, switch or hide tool islands. `center` is the
 * untabbed main content area (sections stack vertically).
 *
 * `DockSection` marks a rendered section with its stable id (picked up by
 * {@link CollapsibleSection} via {@link DockIdContext} to make its title a
 * drag handle). `DockContext` carries the drag lifecycle callbacks provided
 * by `App` (`useDockLayout`).
 */
import type React from 'react';
import { createContext, useContext } from 'react';
import { Codicon } from './ui/Codicon.js';

/** A tabbed corner panel (`center` = the main content area). */
export type DockPanelZone = 'leftTop' | 'leftBottom' | 'rightTop' | 'rightBottom';

/** A dock zone: one of the four tabbed panels or the untabbed center. */
export type DockZone = DockPanelZone | 'center';

/** A side column (`left` | `right`) hosting two tabbed panels. */
export type DockSide = 'left' | 'right';

/** All tabbed panel zones, in layout order. */
export const PANEL_ZONES: DockPanelZone[] = [
  'leftTop',
  'leftBottom',
  'rightTop',
  'rightBottom',
];

/** Which side column each tabbed panel belongs to. */
export const PANEL_ZONE_SIDE: Record<DockPanelZone, DockSide> = {
  leftTop: 'left',
  leftBottom: 'left',
  rightTop: 'right',
  rightBottom: 'right',
};

/** Whether a dock zone is one of the four tabbed panels. */
export function isPanelZone(zone: DockZone): zone is DockPanelZone {
  return zone !== 'center';
}

/**
 * Resolves which section a tabbed panel shows: an explicit `null` choice is
 * a closed tool island, then the persisted user choice when it still lives
 * in the panel, then the panel's default, then the first available section.
 */
export function resolveActiveTab(
  ids: readonly string[],
  chosen: string | null | undefined,
  fallback: string | undefined,
): string | null {
  if (chosen === null) return null;
  if (chosen != null && ids.includes(chosen)) return chosen;
  if (fallback != null && ids.includes(fallback)) return fallback;
  return ids[0] ?? null;
}

/** Per-section dock assignment: section id → zone. */
export type DockLayout = Record<string, DockZone>;

/**
 * Drag/drop callbacks provided by the app shell. Docking uses a custom
 * pointer-event drag (no `draggable` attributes): WebView2 runs real HTML5
 * drags at the OLE level and never dispatches `dragenter`/`dragover`/`drop`
 * to the DOM, so drop targets and hover feedback are resolved via
 * `elementFromPoint` while pointer events stream normally.
 */
export interface DockHandlers {
  /** Id of the section currently being dragged (null = idle). */
  draggingId: string | null;
  /** Zone currently hovered during a drag (drives target highlights). */
  hoverZone: DockZone | null;
  /** Begin a potential pointer drag for the given section id. */
  beginPointerDrag: (id: string, e: React.PointerEvent<HTMLElement>) => void;
  /** Move a section into a zone. */
  moveTo: (id: string, zone: DockZone) => void;
}

/** Section id of the surrounding dock slot (null outside a docked layout). */
export const DockIdContext = createContext<string | null>(null);

/** Drag/drop handlers (null when docking is not wired, e.g. in tests). */
export const DockContext = createContext<DockHandlers | null>(null);

/** Reads the current section's dock id (null when not inside a dock slot). */
export function useDockId(): string | null {
  return useContext(DockIdContext);
}

/** Reads the dock handlers (null when docking is not wired). */
export function useDock(): DockHandlers | null {
  return useContext(DockContext);
}

/**
 * Per-section icons used by the edge icon strips — mirrors the icons each
 * section renders in its `SectionTitle`. Keep in sync with the section
 * components' `icon={…}` props.
 */
export const SECTION_ICONS: Record<string, React.ReactNode> = {
  sessions: <Codicon name="vm-connect" />,
  emulators: <Codicon name="device-mobile" />,
  wizard: <Codicon name="plug" />,
  agents: <Codicon name="robot" />,
  tools: <Codicon name="tools" />,
  toolProgress: <Codicon name="history" />,
  setup: <Codicon name="gear" />,
  about: <Codicon name="info" />,
  livePreview: <Codicon name="device-mobile" />,
  diagnostics: <Codicon name="sync" />,
};

/**
 * Per-section i18n title keys — mirrors each section's `SectionTitle` text;
 * used as the icon-strip button tooltips.
 */
export const SECTION_TITLE_KEYS: Record<string, string> = {
  sessions: 'activeSessions',
  emulators: 'emulatorsTitle',
  wizard: 'connectToDevice',
  agents: 'aiAgents',
  tools: 'tools',
  toolProgress: 'toolCallsHistory',
  setup: 'setupTitle',
  about: 'aboutApp',
  livePreview: 'livePreviewTitle',
  diagnostics: 'diagnostics',
};

/**
 * Wraps a section element, tagging the subtree with its dock section id so
 * nested {@link CollapsibleSection} titles become drag handles.
 */
export function DockSection({
  id,
  children,
}: {
  id: string;
  children: React.ReactNode;
}): React.ReactElement {
  return <DockIdContext.Provider value={id}>{children}</DockIdContext.Provider>;
}
