/**
 * `CollapsibleSection` — a wrapper around Ant Design's `Card` that adds a
 * collapse/expand toggle button in the top-right corner (`extra` area).
 *
 * When collapsed, the card body is hidden and the toggle icon points down;
 * when expanded, the body is visible and the icon points up. The collapsed
 * state is owned by the parent via `collapsed` / `onToggle` so it can be
 * persisted or controlled externally.
 *
 * Any additional `extra` content (e.g. the Diagnostics pin button) is rendered
 * to the left of the collapse toggle.
 */

import { CaretDownOutlined, CaretRightOutlined } from '@ant-design/icons';
import { Card, Space } from 'antd';
import type React from 'react';
import { useCallback } from 'react';
import { AppButton } from './AppButton.js';

/**
 * Props for the {@link CollapsibleSection} component.
 */
export interface CollapsibleSectionProps {
  /** Card title (string or JSX). */
  title: React.ReactNode;
  /** Whether the section body is currently collapsed. */
  collapsed: boolean;
  /** Callback invoked when the user clicks the collapse/expand toggle. */
  onToggle: () => void;
  /** Additional className(s) to merge with the base `section-card` class. */
  className?: string;
  /** Extra content rendered to the left of the collapse toggle (e.g. pin button). */
  extra?: React.ReactNode;
  /** Card body content. */
  children: React.ReactNode;
  /** Translation function for the active locale. */
  t?: (key: string) => string;
}

/**
 * Renders a collapsible card section with a toggle in the top-right corner.
 *
 * @param props - The {@link CollapsibleSectionProps} for the component.
 * @returns The collapsible section card element.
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

  const handleCardClick = useCallback(
    (e: React.MouseEvent<HTMLDivElement>) => {
      const target = e.target as HTMLElement;
      const head = target.closest('.ant-card-head');
      const extraEl = target.closest('.ant-card-extra');
      if (head && !extraEl) {
        console.debug('[CollapsibleSection] action: toggle collapse');
        onToggle();
      }
    },
    [onToggle],
  );

  return (
    <Card
      className={fullClassName}
      title={title}
      onClick={handleCardClick}
      extra={
        <Space size={8}>
          {extra}
          <AppButton
            className="section-collapse-btn"
            type="default"
            size="small"
            icon={collapsed ? <CaretRightOutlined /> : <CaretDownOutlined />}
            onClick={onToggle}
            aria-label={
              t ? (collapsed ? t('expand') : t('collapse')) : collapsed ? 'Expand' : 'Collapse'
            }
            title={
              t ? (collapsed ? t('expand') : t('collapse')) : collapsed ? 'Expand' : 'Collapse'
            }
          />
        </Space>
      }
    >
      {!collapsed && children}
    </Card>
  );
}
