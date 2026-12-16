/**
 * `CollapsibleSection` — docked tool-window section in the IntelliJ New UI
 * style, built on antd `Card`. A 36px header row (section icon + title +
 * right-aligned actions + collapse chevron) over a body pane; sections are
 * tonal islands separated by canvas gutters rather than divider borders.
 *
 * When collapsed, the body is hidden and the chevron points right; when
 * expanded, the body is visible and the chevron points down. The collapsed
 * state is owned by the parent via `collapsed` / `onToggle`.
 *
 * Card slots carry the `tool-window-*` class names and the root keeps
 * `section-card` / `is-collapsed`, which styles and e2e selectors rely on.
 */
import { Card } from 'antd';
import type React from 'react';
import { useCallback, useEffect, useRef } from 'react';
import { useDock, useDockId } from '../dock.js';
import { IconButton } from './IconButton.js';
import { Codicon } from './Codicon.js';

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
  const dockable = dock != null && dockId != null;
  const cardRef = useRef<HTMLDivElement>(null);

  // Header separation stays tonal, not linear: once the body actually
  // scrolls, a faint inset top shadow inside the body marks the overflow.
  useEffect(() => {
    const body = cardRef.current?.querySelector<HTMLElement>(':scope > .tool-window-body');
    if (!body) return undefined;
    const update = () => body.classList.toggle('is-scrolled', body.scrollTop > 0);
    update();
    body.addEventListener('scroll', update, { passive: true });
    return () => body.removeEventListener('scroll', update);
  }, []);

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
      ref={cardRef}
      variant="borderless"
      className={fullClassName}
      classNames={CARD_CLASS_NAMES}
      onClick={onCardClick}
      data-section-id={dockId ?? undefined}
      title={
        <span
          className={`tool-window-title${dockable ? ' is-draggable' : ''}`}
          onPointerDown={dockable ? (e) => dock.beginPointerDrag(dockId, e) : undefined}
        >
          {title}
        </span>
      }
      extra={
        <>
          {extra}
          <IconButton
            className="section-collapse-btn"
            icon={<Codicon name={collapsed ? 'chevron-right' : 'chevron-down'} />}
            onClick={onToggle}
            title={toggleLabel}
          />
        </>
      }
    >
      {children}
    </Card>
  );
}
