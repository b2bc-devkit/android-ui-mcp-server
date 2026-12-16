/**
 * `IconButton` — compact icon-only button in the Devin IDE style.
 *
 * An antd text `Button` styled as a 22px square, borderless hit target with a `var(--bg-hover)` hover state —
 * the same shape used for tool-window toolbar actions and dense row actions
 * (emulator start/stop, session controls). `tone` tints the icon
 * (`accent`/`success`/`danger`) for semantic actions like Start/Stop.
 */

import { Button, type ButtonProps, Tooltip, type TooltipProps } from 'antd';
import type React from 'react';
import { useCallback } from 'react';
import { Codicon } from './Codicon.js';

const LOADING_ICON = <Codicon name="loading" spin />;
const LOADING_PROP = { icon: LOADING_ICON } as const;

/**
 * Props for the {@link IconButton} component.
 */
export interface IconButtonProps
  extends Omit<ButtonProps, 'icon' | 'onClick' | 'title' | 'disabled' | 'loading' | 'className'> {
  /** Icon element rendered inside the button. */
  icon: React.ReactNode;
  /** Click handler. */
  onClick: (e: React.MouseEvent<HTMLButtonElement>) => void;
  /** Accessible label + tooltip text. */
  title: string;
  /** Optional semantic tone applied to the icon color. */
  tone?: 'default' | 'accent' | 'success' | 'danger';
  /** Whether the button is disabled. */
  disabled?: boolean;
  /** Whether the button shows a spinner-like disabled/busy look. */
  loading?: boolean;
  /** Optional extra className(s). */
  className?: string;
  /** Optional data-testid for e2e locators. */
  testId?: string;
  /** Suppresses native/Ant tooltips when a parent popover already explains the control. */
  disableTooltip?: boolean;
  /**
   * When set, `title` renders through an antd `Tooltip` at this placement
   * instead of the native `title` attribute (avoids a double tooltip).
   */
  tooltipPlacement?: TooltipProps['placement'];
}

/**
 * Renders a Devin-style icon-only toolbar button.
 *
 * @param props - The {@link IconButtonProps} for the component.
 * @returns The icon button element.
 */
export function IconButton({
  icon,
  onClick,
  title,
  tone = 'default',
  disabled = false,
  loading = false,
  className,
  testId,
  disableTooltip = false,
  tooltipPlacement,
  ...rest
}: IconButtonProps): React.ReactElement {
  const toneClass = tone === 'default' ? '' : `is-${tone}`;
  const fullClassName = ['icon-btn', toneClass, loading ? 'is-loading' : '', className]
    .filter(Boolean)
    .join(' ');

  const handleClick = useCallback(
    (e: React.MouseEvent<HTMLButtonElement>) => {
      e.stopPropagation();
      if (disabled || loading) return;
      onClick(e);
    },
    [onClick, disabled, loading],
  );

  const button = (
    <Button
      {...rest}
      type="text"
      size="small"
      className={fullClassName}
      icon={icon}
      onClick={handleClick}
      disabled={disabled}
      loading={loading ? LOADING_PROP : false}
      aria-label={title}
      title={disableTooltip || tooltipPlacement ? undefined : title}
      data-testid={testId}
    />
  );

  if (!tooltipPlacement || disableTooltip) return button;
  return (
    <Tooltip title={title} placement={tooltipPlacement}>
      {button}
    </Tooltip>
  );
}
