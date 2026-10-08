/**
 * `SectionTitle` — the icon + label pair shown in every tool-window header.
 *
 * Keeps the `section-title-icon` convention (`section-title-icon-<tone>`
 * selects the muted accent color in CSS) so all section headers look
 * identical and no component re-implements the markup.
 */

import { Space } from 'antd';
import type React from 'react';
import { cloneElement, isValidElement } from 'react';

/**
 * Props for the {@link SectionTitle} component.
 */
export interface SectionTitleProps {
  /** Icon element (e.g. `<Codicon name="device-mobile" />`) rendered before the title. */
  icon: React.ReactNode;
  /** Optional accent tone — becomes `section-title-icon-<tone>` on the icon. */
  iconTone?: string;
  /** Title text or JSX. */
  children: React.ReactNode;
}

/**
 * Renders a tool-window section title.
 *
 * @param props - The {@link SectionTitleProps} for the component.
 * @returns The section title element.
 */
export function SectionTitle({
  icon,
  iconTone,
  children,
}: SectionTitleProps): React.ReactElement {
  const toneClass = iconTone ? `section-title-icon-${iconTone}` : '';
  const renderedIcon = isValidElement(icon)
    ? cloneElement(icon as React.ReactElement<{ className?: string }>, {
        className: [
          'section-title-icon',
          toneClass,
          (icon.props as { className?: string }).className,
        ]
          .filter(Boolean)
          .join(' '),
      })
    : icon;

  return (
    <Space>
      {renderedIcon}
      {children}
    </Space>
  );
}
