/**
 * Codicon — renders VS Code codicon glyphs (the same icon font Devin IDE
 * uses) as a drop-in replacement for the old Ant Design `*Outlined` icons.
 *
 * Usage: `<Codicon name="refresh" />`, optionally `spin` / `rotate` / `style`.
 * Names are bare codicon names (`codicon-refresh` → `name="refresh"`).
 */

import type { CSSProperties, MouseEventHandler } from 'react';
import '@vscode/codicons/dist/codicon.css';

export interface CodiconProps {
  /** Bare codicon name, e.g. `"refresh"` renders `codicon-refresh`. */
  name: string;
  /** Continuous rotation (spinner affordance), like antd's `spin` prop. */
  spin?: boolean;
  /** Static rotation in degrees, like antd's `rotate` prop. */
  rotate?: number;
  className?: string;
  style?: CSSProperties;
  onClick?: MouseEventHandler<HTMLSpanElement>;
}

export function Codicon({ name, spin, rotate, className, style, onClick }: CodiconProps) {
  const mergedStyle =
    rotate !== undefined ? { ...style, transform: `rotate(${rotate}deg)` } : style;
  return (
    <span
      className={`codicon codicon-${name}${spin ? ' codicon-modifier-spin' : ''}${
        className ? ` ${className}` : ''
      }`}
      style={mergedStyle}
      onClick={onClick}
      aria-hidden="true"
    />
  );
}
