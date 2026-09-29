/**
 * `ListRow` — the dense 30px row used by device/session/agent/tool lists.
 *
 * Layout: `[icon] [title + subtitle stacked] [actions right-aligned]`.
 * All rows share the `.row-*` classes defined in `styles/rows.css`; callers
 * pass a semantic class (`device-row`, `session-row`, `agent-row`, …) via
 * `className` so feature-specific CSS can still target the row.
 */

import { Flex } from 'antd';
import type React from 'react';

/**
 * Props for the {@link ListRow} component.
 */
export interface ListRowProps {
  /** Leading icon element. */
  icon?: React.ReactNode;
  /** Primary row label; status dots / tags can be appended inline. */
  title: React.ReactNode;
  /** Secondary monospace line under the title. */
  subtitle?: React.ReactNode;
  /** Right-aligned action buttons. */
  actions?: React.ReactNode;
  /** Extra className(s) merged with the base `list-row` class. */
  className?: string;
}

/**
 * Renders a dense JetBrains-style list row.
 *
 * @param props - The {@link ListRowProps} for the component.
 * @returns The row element.
 */
export function ListRow({
  icon,
  title,
  subtitle,
  actions,
  className,
}: ListRowProps): React.ReactElement {
  const fullClassName = ['list-row', className].filter(Boolean).join(' ');
  return (
    <Flex className={fullClassName} align="center">
      {icon ? <span className="row-icon">{icon}</span> : null}
      <Flex vertical className="row-main">
        <span className="row-title">{title}</span>
        {subtitle ? <span className="row-subtitle">{subtitle}</span> : null}
      </Flex>
      {actions ? <span className="row-actions">{actions}</span> : null}
    </Flex>
  );
}
