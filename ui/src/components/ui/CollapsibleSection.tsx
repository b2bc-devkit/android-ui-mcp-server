/**
 * `CollapsibleSection` — docked tool-window section in the IntelliJ New UI
 * style. A 28px header row (chevron + title + right-aligned actions) over a
 * body pane; sections are separated by `1px` divider borders rather than
 * floating cards.
 *
 * When collapsed, the body is hidden and the chevron points right; when
 * expanded, the body is visible and the chevron points down. The collapsed
 * state is owned by the parent via `collapsed` / `onToggle`.
 *
 * The element keeps the historical class names (`section-card`,
 * `ant-card-head-title`, `ant-card-extra`, `section-collapse-btn`,
 * `is-collapsed`) so existing e2e selectors keep working.
 */

import { CaretRightOutlined } from '@ant-design/icons';
import type React from 'react';
import { useCallback } from 'react';
import { IconButton } from './IconButton.js';

/**
 * Props for the {@link CollapsibleSection} component.
 */
export interface CollapsibleSectionProps {
  /** Section title (string or JSX). */
  title: React.ReactNode;
  /** Whether the section body is currently collapsed. */
  collapsed: boolean;
  /** Callback invoked when the user toggles the section. */
  onToggle: () => void;
  /** Additional className(s) merged with the base `section-card` class. */
  className?: string;
  /** Actions rendered right-aligned in the header (e.g. buttons, badges). */
  extra?: React.ReactNode;
  /** Section body content. */
  children: React.ReactNode;
  /** Translation function for the active locale. */
  t?: (key: string) => string;
}

/**
 * Renders a collapsible tool-window section.
 *
 * @param props - The {@link CollapsibleSectionProps} for the component.
 * @returns The section element.
 */
export function CollapsibleSection({
  title,
  collapsed,
  onToggle,
  className,
  extra,
  children,
  t,
}: CollapsibleSectionProps): React.ReactElement {
  const fullClassName = ['section-card', className, collapsed ? 'is-collapsed' : '']
    .filter(Boolean)
    .join(' ');

  const toggleLabel = t
    ? collapsed
      ? t('expand')
      : t('collapse')
    : collapsed
      ? 'Expand'
      : 'Collapse';

  const onHeaderClick = useCallback(
    (e: React.MouseEvent<HTMLElement>) => {
      // Clicks inside the actions area belong to the action controls.
      if ((e.target as HTMLElement).closest('.tool-window-actions')) return;
      console.debug('[CollapsibleSection] action: toggle collapse');
      onToggle();
    },
    [onToggle],
  );

  return (
    <section className={fullClassName}>
      {/* oxlint-disable jsx-a11y/click-events-have-key-events, jsx-a11y/no-static-element-interactions -- the collapse <button> inside provides keyboard access; the header click mirrors the original Card-head behaviour */}
      <div className="tool-window-header ant-card-head" onClick={onHeaderClick}>
        <IconButton
          className="section-collapse-btn"
          icon={<CaretRightOutlined rotate={collapsed ? 0 : 90} />}
          onClick={onToggle}
          title={toggleLabel}
        />
        <span className="tool-window-title ant-card-head-title">{title}</span>
        <span className="tool-window-actions ant-card-extra">{extra}</span>
      </div>
      <div className="tool-window-body ant-card-body">{children}</div>
    </section>
  );
}
