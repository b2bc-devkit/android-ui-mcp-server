/**
 * Docking infrastructure — IntelliJ-style drag & drop of tool windows
 * between the left/right/top/bottom edge zones and the center area.
 *
 * `DockSection` marks a rendered section with its stable id (picked up by
 * {@link CollapsibleSection} via {@link DockIdContext} to make its title a
 * drag handle). `DockContext` carries the drag lifecycle callbacks provided
 * by `App` (`useDockLayout`).
 */

import {
  ApiOutlined,
  HistoryOutlined,
  InfoCircleOutlined,
  MobileOutlined,
  RobotOutlined,
  SettingOutlined,
  SyncOutlined,
  ToolOutlined,
  WifiOutlined,
} from '@ant-design/icons';
import type React from 'react';
import { createContext, useContext } from 'react';

/** A dock edge zone (`center` = the main content area). */
export type DockZone = 'left' | 'right' | 'top' | 'bottom' | 'center';

/** Per-section dock assignment: section id → zone. */
export type DockLayout = Record<string, DockZone>;

/**
 * Drag/drop callbacks provided by the app shell. `startDrag` receives the
 * native drag event so the handler can configure the `DataTransfer` payload.
 */
export interface DockHandlers {
  /** Id of the section currently being dragged (null = idle). */
  draggingId: string | null;
  /** Begin a drag for the given section id. */
  startDrag: (id: string, e: React.DragEvent<HTMLElement>) => void;
  /** End the current drag (drops handled separately). */
  endDrag: () => void;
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
  sessions: <ApiOutlined />,
  wifiQuickConnect: <WifiOutlined />,
  emulators: <MobileOutlined />,
  wizard: <ApiOutlined />,
  agents: <RobotOutlined />,
  tools: <ToolOutlined />,
  toolProgress: <HistoryOutlined />,
  setup: <SettingOutlined />,
  about: <InfoCircleOutlined />,
  livePreview: <MobileOutlined />,
  diagnostics: <SyncOutlined />,
};

/**
 * Per-section i18n title keys — mirrors each section's `SectionTitle` text;
 * used as the icon-strip button tooltips.
 */
export const SECTION_TITLE_KEYS: Record<string, string> = {
  sessions: 'activeSessions',
  wifiQuickConnect: 'wifiQuickConnectSection',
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
