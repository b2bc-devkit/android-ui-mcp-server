/**
 * `ScrollArea` — the shared horizontal/vertical scroll container.
 *
 * Wraps `simplebar-react` with the app's default chrome: thin Devin-style
 * scrollbars, `forceVisible="x"` so the horizontal track is always present
 * when content overflows, and `autoHide={false}` for a stable layout.
 */

import type React from 'react';
import SimpleBar from 'simplebar-react';

/**
 * Props for the {@link ScrollArea} component.
 */
export interface ScrollAreaProps {
  /** Content to render inside the scrollable area. */
  children: React.ReactNode;
  /** Optional className applied to the SimpleBar root. */
  className?: string;
  /** Optional style applied to the SimpleBar root (e.g. maxHeight). */
  style?: React.CSSProperties;
  /** Axis whose scrollbar stays visible when overflowing ('x' | 'y'). */
  forceVisible?: 'x' | 'y' | boolean;
}

/**
 * Renders children inside a thin-scrollbar scroll container.
 *
 * @param props - The {@link ScrollAreaProps} for the component.
 * @returns The scrollable wrapper element.
 */
export function ScrollArea({
  children,
  className,
  style,
  forceVisible = 'x',
}: ScrollAreaProps): React.ReactElement {
  return (
    <SimpleBar
      className={className}
      style={style}
      forceVisible={forceVisible}
      autoHide={false}
    >
      {children}
    </SimpleBar>
  );
}
