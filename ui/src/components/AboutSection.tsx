/**
 * About section component for the admin UI.
 *
 * Renders the project README.md (fetched from the server's /readme
 * endpoint) as Markdown in a dedicated collapsible card.
 */

import { InfoCircleOutlined } from '@ant-design/icons';
import { Skeleton, Space, Typography } from 'antd';
import type React from 'react';
import { lazy, Suspense } from 'react';
import SimpleBar from 'simplebar-react';
import { CollapsibleSection } from './CollapsibleSection.js';
import { UpdateChecker } from './UpdateChecker.js';

// react-markdown + remark-gfm are heavy — lazy-load the renderer so it stays
// out of the initial bundle.
const MarkdownRenderer = lazy(() =>
  import('./MarkdownRenderer.js').then((m) => ({ default: m.MarkdownRenderer })),
);

const FULL_WIDTH_STYLE: React.CSSProperties = { width: '100%' };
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
  /** Current app version (from bootstrap) — used by the update checker. */
  appVersion?: string;
}

/**
 * Renders the "O aplikacji" section of the admin UI.
 *
 * @param props - The {@link AboutSectionProps} for the component.
 * @returns The about section JSX element.
 */
export function AboutSection({
  t,
  readme,
  collapsed,
  onToggleCollapse,
  appVersion,
}: AboutSectionProps): React.ReactElement {
  return (
    <CollapsibleSection
      className="stacked-section about-section"
      title={
        <Space>
          <InfoCircleOutlined className="section-title-icon section-title-icon-about" />
          {t('aboutApp')}
        </Space>
      }
      collapsed={collapsed}
      onToggle={onToggleCollapse}
      t={t}
    >
      <Space direction="vertical" size="middle" style={FULL_WIDTH_STYLE}>
        {appVersion ? <UpdateChecker currentVersion={appVersion} t={t} /> : null}
        {readme === null ? (
          <Skeleton active paragraph={SKELETON_PARAGRAPH_CONFIG} />
        ) : readme ? (
          <SimpleBar style={SIMPLEBAR_STYLE} autoHide={false}>
            <div className="info-readme">
              <Suspense fallback={<Skeleton active paragraph={SKELETON_MD_FALLBACK} />}>
                <MarkdownRenderer>{readme}</MarkdownRenderer>
              </Suspense>
            </div>
          </SimpleBar>
        ) : (
          <Typography.Text type="danger">{t('readmeUnavailable')}</Typography.Text>
        )}
      </Space>
    </CollapsibleSection>
  );
}
