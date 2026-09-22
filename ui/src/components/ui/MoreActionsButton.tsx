/**
 * `MoreActionsButton` — the "kebab" (⋮) overflow menu used on dense rows.
 *
 * Wraps an {@link IconButton} in an antd `Dropdown` so secondary/destructive
 * actions (rename, delete, kill, …) live behind a consistent affordance
 * instead of crowding the row with buttons.
 */

import { MoreOutlined } from '@ant-design/icons';
import type { MenuProps } from 'antd';
import { Dropdown } from 'antd';
import type React from 'react';
import { useMemo } from 'react';
import { IconButton } from './IconButton.js';

const CLICK_TRIGGER: Array<'click' | 'hover' | 'contextMenu'> = ['click'];
const NOOP = (): void => {};

/**
 * Props for the {@link MoreActionsButton} component.
 */
export interface MoreActionsButtonProps {
  /** antd menu items shown in the dropdown. */
  items: NonNullable<MenuProps['items']>;
  /** Called when a menu item is selected. */
  onMenuClick: NonNullable<MenuProps['onClick']>;
  /** Whether the button and its menu are disabled. */
  disabled?: boolean;
  /** Whether the button shows the busy/loading look. */
  loading?: boolean;
  /** Accessible label + tooltip text. */
  title?: string;
}

/**
 * Renders a kebab icon button that opens a dropdown menu on click.
 *
 * @param props - The {@link MoreActionsButtonProps} for the component.
 * @returns The dropdown-wrapped icon button element.
 */
export function MoreActionsButton({
  items,
  onMenuClick,
  disabled = false,
  loading = false,
  title = 'More actions',
}: MoreActionsButtonProps): React.ReactElement {
  const menu = useMemo(() => ({ items, onClick: onMenuClick }), [items, onMenuClick]);

  return (
    <Dropdown menu={menu} trigger={CLICK_TRIGGER} disabled={disabled}>
      <IconButton
        icon={<MoreOutlined />}
        onClick={NOOP}
        title={title}
        disabled={disabled}
        loading={loading}
      />
    </Dropdown>
  );
}
