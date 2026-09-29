/**
 * `StatusDot` — the small colored dot used to signal entity state
 * (session online/offline, emulator running/stopped, IPC channel state).
 *
 * Renders an antd status `Badge` with an `is-<status>` modifier; colors come
 * from the design tokens (`--status-success`, `--status-warning`,
 * `--status-error`, `--text-muted`).
 */

import { Badge } from 'antd';
import type React from 'react';

/** Semantic states the dot can display. */
export type StatusDotStatus = 'on' | 'off' | 'connecting' | 'error';

const STATUS_COLOR: Record<StatusDotStatus, string> = {
  on: 'var(--status-success)',
  off: 'var(--text-muted)',
  connecting: 'var(--status-warning)',
  error: 'var(--status-error)',
};

/**
 * Props for the {@link StatusDot} component.
 */
export interface StatusDotProps {
  /** Semantic state to display. */
  status: StatusDotStatus;
  /** Optional tooltip text. */
  title?: string;
  /** Optional extra className(s) merged with the base classes. */
  className?: string;
}

/**
 * Renders a status indicator dot.
 *
 * @param props - The {@link StatusDotProps} for the component.
 * @returns The status dot element.
 */
export function StatusDot({ status, title, className }: StatusDotProps): React.ReactElement {
  const fullClassName = ['status-dot', `is-${status}`, className].filter(Boolean).join(' ');
  return <Badge color={STATUS_COLOR[status]} title={title} className={fullClassName} />;
}
