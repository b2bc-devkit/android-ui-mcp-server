/**
 * Setup section component for the admin UI.
 *
 * Detects installed IDEs and AI agents (via {@link useSetupClients}), then
 * lets the user add the packaged Android UI MCP Server to the selected
 * clients' MCP configs. Each client renders as a {@link SetupClientCard}.
 */

import { PlusCircleOutlined, ReloadOutlined, SettingOutlined } from '@ant-design/icons';
import { Card, Skeleton, Space, Typography } from 'antd';
import type React from 'react';
import { memo } from 'react';
import { useSetupClients } from '../hooks/useSetupClients.js';
import { SetupClientCard } from './SetupClientCard.js';
import { AppButton, CollapsibleSection, EmptyText, SectionTitle } from './ui/index.js';
import { FULL_WIDTH_STYLE } from '../utils/styles.js';

const SKELETON_AVATAR = { size: 'small', shape: 'square' } as const;
const SKELETON_PARAGRAPH = { rows: 1, width: '60%' } as const;
const SKELETON_TITLE = { width: '40%' } as const;

/**
 * Props for the {@link SetupSection} component.
 */
export interface SetupSectionProps {
  /** Translation function for the active locale. */
  t: (key: string) => string;
  /** Whether the section body is currently collapsed. */
  collapsed: boolean;
  /** Callback invoked when the user clicks the collapse/expand toggle. */
  onToggleCollapse: () => void;
}

/**
 * Renders the "Setup Android MCP Server" section of the admin UI.
 *
 * @param props - The {@link SetupSectionProps} for the component.
 * @returns The setup section JSX element.
 */
export const SetupSection = memo(({
  t,
  collapsed,
  onToggleCollapse,
}: SetupSectionProps): React.ReactElement => {
  const {
    clients,
    selectedIds,
    loading,
    applying,
    message,
    messageTone,
    fetchClients,
    toggleClient,
    handleApply,
  } = useSetupClients(t, !collapsed);

  const groupLabel = (kind: 'ide' | 'agent') =>
    kind === 'agent' ? t('setupAiAgents') || 'AI Agents' : t('setupIdes') || 'IDEs';

  const grouped = clients.reduce(
    (acc, client) => {
      acc[client.kind].push(client);
      return acc;
    },
    { ide: [] as typeof clients, agent: [] as typeof clients },
  );

  return (
    <CollapsibleSection
      className="stacked-section setup-section"
      title={
        <SectionTitle icon={<SettingOutlined />} iconTone="setup">
          {t('setupTitle') || 'Setup Android MCP Server'}
        </SectionTitle>
      }
      collapsed={collapsed}
      onToggle={onToggleCollapse}
      t={t}
    >
      <Typography.Paragraph className="setup-description">
        {t('setupDescription') ||
          'Detect your installed IDEs and AI agents, then add this MCP server to the ones you choose.'}
      </Typography.Paragraph>

      {loading && clients.length === 0 && (
        <Space direction="vertical" size={12} style={FULL_WIDTH_STYLE} className="setup-loading">
          {[0, 1, 2, 3].map((i) => (
            <Card key={i} size="small" className="setup-client-card">
              <Skeleton
                active
                avatar={SKELETON_AVATAR}
                paragraph={SKELETON_PARAGRAPH}
                title={SKELETON_TITLE}
              />
            </Card>
          ))}
        </Space>
      )}

      {!loading && clients.length === 0 && !message && (
        <EmptyText>{t('setupNoClients') || 'No clients detected.'}</EmptyText>
      )}

      {(['ide', 'agent'] as const).map((kind) => {
        const items = grouped[kind];
        if (items.length === 0) return null;
        return (
          <div key={kind} className="setup-group">
            <Typography.Text className="setup-group-title" type="secondary">
              {groupLabel(kind)}
            </Typography.Text>
            {items.map((client) => (
              <SetupClientCard
                key={client.id}
                client={client}
                checked={selectedIds.has(client.id)}
                onToggle={toggleClient}
                t={t}
              />
            ))}
          </div>
        );
      })}

      {message ? (
        <Typography.Paragraph className={`setup-message setup-message-${messageTone}`}>
          {message}
        </Typography.Paragraph>
      ) : null}

      <div className="setup-actions">
        <AppButton
          type="primary"
          icon={<PlusCircleOutlined />}
          loading={applying}
          disabled={loading || clients.length === 0}
          onClick={handleApply}
        >
          {t('setupAddToSelected') || 'Add to selected'}
        </AppButton>
        <AppButton
          icon={<ReloadOutlined />}
          onClick={fetchClients}
          loading={loading}
          disabled={loading}
        >
          {t('setupRefresh') || 'Refresh'}
        </AppButton>
      </div>
    </CollapsibleSection>
  );
});
