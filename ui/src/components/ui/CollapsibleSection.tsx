/**
 * `CollapsibleSection` — docked tool-window section in the IntelliJ New UI
 * style, built on antd `Card`. A 28px header row (chevron + title +
 * right-aligned actions) over a body pane; sections are separated by `1px`
 * divider borders rather than floating cards.
 *
 * When collapsed, the body is hidden and the chevron points right; when
 * expanded, the body is visible and the chevron points down. The collapsed
 * state is owned by the parent via `collapsed` / `onToggle`.
 *
 * Card slots carry the `tool-window-*` class names and the root keeps
 * `section-card` / `is-collapsed`, which styles and e2e selectors rely on.
 */

import { CaretRightOutlined } from '@ant-design/icons';
import { Card } from 'antd';
import type React from 'react';
import { useCallback } from 'react';
import { useDock, useDockId } from '../dock.js';
import { IconButton } from './IconButton.js';

// Card's own title slot gets `tool-window-title-wrap` so the `.tool-window-title`
// class is carried only by the inner draggable span (e2e targets exactly one
// element as the drag handle).
const CARD_CLASS_NAMES = {
  header: 'tool-window-header',
  title: 'tool-window-title-wrap',
  extra: 'tool-window-actions',
  body: 'tool-window-body',
};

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
  const dockId = useDockId();
  const dock = useDock();
  const draggable = dock != null && dockId != null;

  const fullClassName = [
    'section-card',
    className,
    collapsed ? 'is-collapsed' : '',
    dock?.draggingId === dockId ? 'is-dragging' : '',
  ]
    .filter(Boolean)
    .join(' ');

  const toggleLabel = t
    ? collapsed
      ? t('expand')
      : t('collapse')
    : collapsed
      ? 'Expand'
      : 'Collapse';

  // Clicking anywhere on the header row toggles, except inside the actions
  // area (those clicks belong to the action controls).
  const onCardClick = useCallback(
    (e: React.MouseEvent<HTMLDivElement>) => {
      const target = e.target as HTMLElement;
      const header = target.closest('.tool-window-header');
      if (!header || header.parentElement !== e.currentTarget) return;
      if (target.closest('.tool-window-actions')) return;
      onToggle();
    },
    [onToggle],
  );

  return (
    <Card
      variant="borderless"
      className={fullClassName}
      classNames={CARD_CLASS_NAMES}
      onClick={onCardClick}
      data-section-id={dockId ?? undefined}
      title={
        <>
          <IconButton
            className="section-collapse-btn"
            icon={<CaretRightOutlined rotate={collapsed ? 0 : 90} />}
            onClick={onToggle}
            title={toggleLabel}
          />
          <span
            className={`tool-window-title${draggable ? ' is-draggable' : ''}`}
            draggable={draggable}
            onDragStart={
              draggable
                ? (e) => {
                    e.stopPropagation();
                    dock.startDrag(dockId, e);
                  }
                : undefined
            }
            onDragEnd={draggable ? dock.endDrag : undefined}
          >
            {title}
          </span>
        </>
      }
      extra={extra}
    >
      {children}
    </Card>
  );
}
