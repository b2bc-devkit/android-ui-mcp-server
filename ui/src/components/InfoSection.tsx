/**
 * Info/status section component for the admin UI.
 *
 * Renders the "wizard readonly" card containing the manual status alert
 * (success or error depending on content), either the setup-completed
 * banner or the localized status message, and the project README.md
 * (fetched from the server's /readme endpoint) rendered as Markdown so
 * the section always contains valuable information about the application.
 */
import type React from 'react';
import { Alert, Card, Collapse, Skeleton, Space, Typography } from 'antd';
import { CaretRightOutlined } from '@ant-design/icons';
import SimpleBar from 'simplebar-react';
import { MarkdownRenderer } from './MarkdownRenderer.js';

/**
 * Props for the {@link InfoSection} component.
 */
export interface InfoSectionProps {
  /** Translation function for the active locale. */
  t: (key: string) => string;
  /** Manual status text; when non-empty an alert is shown. */
  manualStatus: string;
  /** Whether the setup-completed banner should be visible. */
  setupCompletedBannerVisible: boolean;
  /** Whether the setup has finished. */
  isFinished: boolean;
  /** Whether the wizard is locked (read-only). */
  wizardLocked: boolean;
  /** Whether there are tracked sessions. */
  hasTrackedSessions: boolean;
  /** Current setup phase. */
  phase: string;
  /** Localized status message to display when no banner is shown. */
  localizedStatusMessage: string;
  /** README.md content (`null` = loading, `undefined` = not found, `string` = content). */
  readme: string | null | undefined;
}

/**
 * Renders the info/status section of the admin UI.
 *
 * @param props - The {@link InfoSectionProps} for the component.
 * @returns The info section JSX element.
 */
export function InfoSection({
  t,
  manualStatus,
  setupCompletedBannerVisible,
  isFinished,
  wizardLocked,
  hasTrackedSessions,
  phase,
  localizedStatusMessage,
  readme
}: InfoSectionProps): React.ReactElement {
  return (
    <Card className="section-card stacked-section info-section" title={t('wizardReadonly')}>
      <Space direction="vertical" size={10} style={{ width: '100%' }}>
        {manualStatus && (
          <Alert
            type={/error|błąd|erro|erreur|fehler|ошиб|错误|エラー|오류|त्रुटि|خطأ/i.test(manualStatus) ? 'error' : 'success'}
            message={manualStatus}
            showIcon
          />
        )}
        {(setupCompletedBannerVisible || isFinished)
          ? <Alert type="success" showIcon message={t('finished')} />
          : !wizardLocked && !(hasTrackedSessions && phase === 'waiting-choice') && (
              <Typography.Text type="secondary">{localizedStatusMessage || t('infoNoStatus')}</Typography.Text>
            )}

        {readme === null ? (
          <Skeleton active paragraph={{ rows: 6 }} />
        ) : readme ? (
          <Collapse
            size="small"
            defaultActiveKey={['readme']}
            expandIcon={({ isActive }) => (
              <CaretRightOutlined rotate={isActive ? 90 : 0} style={{ fontSize: 12 }} />
            )}
            items={[{
              key: 'readme',
              label: <Typography.Text strong>{t('aboutApp')}</Typography.Text>,
              children: (
                <SimpleBar style={{ maxHeight: 400 }} autoHide={false}>
                  <div className="info-readme">
                    <MarkdownRenderer>{readme}</MarkdownRenderer>
                  </div>
                </SimpleBar>
              )
            }]}
          />
        ) : null}
      </Space>
    </Card>
  );
}
