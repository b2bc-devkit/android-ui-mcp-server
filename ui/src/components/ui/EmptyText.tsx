/**
 * `EmptyText` — the muted single-line placeholder shown when a list or
 * section has no content ("No active sessions.", "No emulators.", …).
 *
 * Centralizes the `type="secondary"` styling so empty states read
 * consistently across the app.
 */

import { Typography } from 'antd';
import type React from 'react';

/**
 * Props for the {@link EmptyText} component.
 */
export interface EmptyTextProps {
  /** Text or JSX shown as the empty state. */
  children: React.ReactNode;
  /** Render with the danger color (e.g. errors) instead of muted. */
  danger?: boolean;
  /** Optional extra className(s). */
  className?: string;
}

/**
 * Renders a muted empty-state line.
 *
 * @param props - The {@link EmptyTextProps} for the component.
 * @returns The empty-state element.
 */
export function EmptyText({ children, danger, className }: EmptyTextProps): React.ReactElement {
  return (
    <Typography.Text type={danger ? 'danger' : 'secondary'} className={className}>
      {children}
    </Typography.Text>
  );
}
