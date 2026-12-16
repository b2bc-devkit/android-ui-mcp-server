/**
 * `AppButton` — shared button component wrapping Ant Design's `Button`.
 *
 * Enforces consistent styling across the entire admin UI:
 * - Fixed font size (12px) and weight (600), matching the MCP stop button
 * - Fixed height (32px default, 24px when `size="small"`)
 * - Rounded corners (8px)
 * - Every button MUST have an icon — the `icon` prop is required
 *
 * Usage:
 * ```tsx
 * <AppButton type="primary" danger icon={<Codicon name="stop-circle" />} onClick={onStop}>
 *   Stop Server
 * </AppButton>
 * ```
 */

import type { ButtonProps } from 'antd';
import { Button } from 'antd';
import type React from 'react';
import { Codicon } from './Codicon.js';

const LOADING_ICON = <Codicon name="loading" spin />;
const LOADING_PROP = { icon: LOADING_ICON } as const;

/**
 * Props for {@link AppButton}. Extends Ant Design's `ButtonProps` but makes
 * the `icon` prop **required** so every button has a visual icon.
 */
export interface AppButtonProps extends Omit<ButtonProps, 'icon'> {
  /** Required icon element shown before the button label. */
  icon: NonNullable<ButtonProps['icon']>;
  /** Optional extra className(s) merged with the base `app-btn` class. */
  className?: string;
  /** Button content (label text or JSX). */
  children?: React.ReactNode;
  /** Optional data-testid for e2e locators. */
  testId?: string;
}

/**
 * Renders a consistently-styled button with a required icon.
 *
 * @param props - The {@link AppButtonProps} for the component.
 * @returns The button JSX element.
 */
export function AppButton({
  icon,
  className,
  children,
  testId,
  loading,
  ...rest
}: AppButtonProps): React.ReactElement {
  const fullClassName = ['app-btn', className].filter(Boolean).join(' ');
  const loadingProp = loading === true ? LOADING_PROP : loading;
  return (
    <Button
      icon={icon}
      className={fullClassName}
      data-testid={testId}
      loading={loadingProp}
      {...rest}
    >
      {children}
    </Button>
  );
}
