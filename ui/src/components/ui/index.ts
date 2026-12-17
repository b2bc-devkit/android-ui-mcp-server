/**
 * Shared UI primitives — the single source of truth for reusable visual
 * building blocks (buttons, status indicators, rows, section chrome).
 *
 * Every feature component MUST compose these primitives instead of
 * re-implementing ad-hoc markup. Add new primitives here rather than
 * duplicating patterns inside feature components.
 */

export { AppButton } from './AppButton.js';
export type { AppButtonProps } from './AppButton.js';
export { Codicon } from './Codicon.js';
export type { CodiconProps } from './Codicon.js';
export { FlagIcon } from './FlagIcon.js';
export type { FlagIconProps } from './FlagIcon.js';
export { CollapsibleSection } from './CollapsibleSection.js';
export type { CollapsibleSectionProps } from './CollapsibleSection.js';
export { EmptyText } from './EmptyText.js';
export type { EmptyTextProps } from './EmptyText.js';
export { IconButton } from './IconButton.js';
export type { IconButtonProps } from './IconButton.js';
export { JsonPayload } from './JsonPayload.js';
export type { JsonPayloadProps } from './JsonPayload.js';
export { ListRow } from './ListRow.js';
export type { ListRowProps } from './ListRow.js';
export { MoreActionsButton } from './MoreActionsButton.js';
export type { MoreActionsButtonProps } from './MoreActionsButton.js';
export { ScrollArea } from './ScrollArea.js';
export type { ScrollAreaProps } from './ScrollArea.js';
export { SectionTitle } from './SectionTitle.js';
export type { SectionTitleProps } from './SectionTitle.js';
export { StatusDot } from './StatusDot.js';
export type { StatusDotProps, StatusDotStatus } from './StatusDot.js';
