/**
 * About section component for the admin UI.
 *
 * Renders the project README.md (fetched from the server's /readme
 * endpoint) as Markdown in a dedicated collapsible card.
 */
import { Skeleton, Space, Typography } from 'antd';
import type React from 'react';
import { lazy, memo, Suspense } from 'react';
import { Codicon, CollapsibleSection, ScrollArea, SectionTitle } from './ui/index.js';
import { FULL_WIDTH_STYLE } from '../utils/styles.js';

// react-markdown + remark-gfm are heavy — lazy-load the renderer so it stays
// out of the initial bundle.
const MarkdownRenderer = lazy(() =>
  import('./MarkdownRenderer.js').then((m) => ({ default: m.MarkdownRenderer })),
);

const SKELETON_PARAGRAPH_CONFIG = { rows: 6 };
const SKELETON_MD_FALLBACK = { rows: 4 };
const SIMPLEBAR_STYLE: React.CSSProperties = { maxHeight: 400 };

/**
 * Props for the {@link AboutSection} component.
 */
export interface AboutSectionProps {
  /** Translation function for the active locale. */
  t: (key: string) => string;
  /** README.md content (`null` = loading, `undefined` = not found, `string` = content). */
  readme: string | null | undefined;
  /** Whether the section body is currently collapsed. */
  collapsed: boolean;
  /** Callback invoked when the user clicks the collapse/expand toggle. */
  onToggleCollapse: () => void;
  /** Current app version (from bootstrap). */
  appVersion?: string;
}

/**
 * Renders the "O aplikacji" section of the admin UI.
 *
 * @param props - The {@link AboutSectionProps} for the component.
 * @returns The about section JSX element.
 */
export const AboutSection = memo(({
  t,
  readme,
  collapsed,
  onToggleCollapse,
  appVersion,
}: AboutSectionProps): React.ReactElement => {
  return (
    <CollapsibleSection
      className="stacked-section about-section"
      title={
        <SectionTitle icon={<Codicon name="info" />} iconTone="about">
          {t('aboutApp')}
        </SectionTitle>
      }
      collapsed={collapsed}
      onToggle={onToggleCollapse}
      t={t}
    >
      <Space direction="vertical" size="middle" style={FULL_WIDTH_STYLE}>
        {appVersion ? (
          <Typography.Text type="secondary">
            {t('currentVersion')}: {appVersion}
          </Typography.Text>
        ) : null}
        {readme === null ? (
          <Skeleton active paragraph={SKELETON_PARAGRAPH_CONFIG} />
        ) : readme ? (
          <ScrollArea style={SIMPLEBAR_STYLE} forceVisible={false}>
            <div className="info-readme">
              <Suspense fallback={<Skeleton active paragraph={SKELETON_MD_FALLBACK} />}>
                <MarkdownRenderer>{readme}</MarkdownRenderer>
              </Suspense>
            </div>
          </ScrollArea>
        ) : (
          <Typography.Text type="danger">{t('readmeUnavailable')}</Typography.Text>
        )}
      </Space>
    </CollapsibleSection>
  );
});
