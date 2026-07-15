/**
 * AI agents list component for the admin UI.
 *
 * Renders the "AI agents" card containing a list of connected agents with
 * status badges (in-use/idle), active invocation counts, and the active
 * tools per agent.
 */

import { DisconnectOutlined, RobotOutlined } from '@ant-design/icons';
import { Alert, Space, Tag, Typography } from 'antd';
import type React from 'react';
import type { AiAgent } from '../types.js';
import { AppButton } from './AppButton.js';
import { CollapsibleSection } from './CollapsibleSection.js';

/**
 * Props for the {@link AgentsList} component.
 */
export interface AgentsListProps {
  /** Translation function for the active locale. */
  t: (key: string) => string;
  /** List of AI agents currently connected to the MCP server. */
  aiAgents: AiAgent[];
  /** Whether the section body is currently collapsed. */
  collapsed: boolean;
  /** Callback invoked when the user clicks the collapse/expand toggle. */
  onToggleCollapse: () => void;
  /** Callback invoked when the user clicks "disconnect" for an agent. */
  onDisconnectAgent: (id: string) => void;
  /** In-flight session/agent action key, or null when idle. */
  sessionActionInFlight: string | null;
}

/**
 * Renders the AI agents section of the admin UI.
 *
 * @param props - The {@link AgentsListProps} for the component.
 * @returns The agents list JSX element.
 */
export function AgentsList({
  t,
  aiAgents,
  collapsed,
  onToggleCollapse,
  onDisconnectAgent,
  sessionActionInFlight,
}: AgentsListProps): React.ReactElement {
  return (
    <CollapsibleSection
      className="stacked-section"
      title={
        <Space>
          <RobotOutlined className="section-title-icon section-title-icon-agents" />
          {t('aiAgents')}
        </Space>
      }
      collapsed={collapsed}
      onToggle={onToggleCollapse}
      t={t}
    >
      <Space direction="vertical" size={10} style={{ width: '100%' }}>
        {aiAgents.length === 0 && (
          <Typography.Text type="secondary">{t('noAgents')}</Typography.Text>
        )}
        {aiAgents.map((agent) => {
          const actionKey = `disconnect-agent:${agent.id}`;
          return (
            <Alert
              key={agent.id}
              showIcon
              type={agent.inUse ? 'success' : 'info'}
              message={
                <Space size={8} wrap>
                  <Typography.Text strong>{agent.label}</Typography.Text>
                  <Tag color={agent.inUse ? 'green' : 'default'}>
                    {agent.inUse ? t('inUse') : t('idle')}
                  </Tag>
                  <Tag color="blue">
                    {t('countPrefix')}
                    {agent.activeInvocations}
                  </Tag>
                </Space>
              }
              description={
                <Space size={[6, 6]} wrap>
                  <Typography.Text code>{agent.id}</Typography.Text>
                  {agent.activeTools.map((toolName) => (
                    <Tag key={`${agent.id}:${toolName}`} color="geekblue">
                      {toolName}
                    </Tag>
                  ))}
                </Space>
              }
              action={
                <AppButton
                  size="small"
                  danger
                  icon={<DisconnectOutlined />}
                  // biome-ignore lint/performance/noJsxPropsBind: handler depends on loop variable agent.id
                  onClick={() => onDisconnectAgent(agent.id)}
                  loading={sessionActionInFlight === actionKey}
                  disabled={sessionActionInFlight !== null}
                >
                  {t('disconnect')}
                </AppButton>
              }
            />
          );
        })}
      </Space>
    </CollapsibleSection>
  );
}
