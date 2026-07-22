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
import { useCallback } from 'react';
import type { AiAgent } from '../types.js';
import { AppButton } from './AppButton.js';
import { CollapsibleSection } from './CollapsibleSection.js';

const FULL_WIDTH_STYLE: React.CSSProperties = { width: '100%' };
const DESCRIPTION_SPACE_SIZE: [number, number] = [6, 6];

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
      <Space direction="vertical" size={10} style={FULL_WIDTH_STYLE}>
        {aiAgents.length === 0 && (
          <Typography.Text type="secondary">{t('noAgents')}</Typography.Text>
        )}
        {aiAgents.map((agent) => {
          const actionKey = `disconnect-agent:${agent.id}`;
          return (
            <AgentAlert
              key={agent.id}
              agent={agent}
              t={t}
              actionKey={actionKey}
              onDisconnectAgent={onDisconnectAgent}
              sessionActionInFlight={sessionActionInFlight}
            />
          );
        })}
      </Space>
    </CollapsibleSection>
  );
}

interface AgentAlertProps {
  agent: AiAgent;
  t: (key: string) => string;
  actionKey: string;
  onDisconnectAgent: (id: string) => void;
  sessionActionInFlight: string | null;
}

function AgentAlert({
  agent,
  t,
  actionKey,
  onDisconnectAgent,
  sessionActionInFlight,
}: AgentAlertProps): React.ReactElement {
  const handleDisconnect = useCallback(() => {
    console.debug('[AgentsList] action: disconnect agent: ', agent.id);
    onDisconnectAgent(agent.id);
  }, [agent.id, onDisconnectAgent]);

  return (
    <Alert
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
        <Space size={DESCRIPTION_SPACE_SIZE} wrap>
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
          onClick={handleDisconnect}
          loading={sessionActionInFlight === actionKey}
          disabled={sessionActionInFlight !== null}
        >
          {t('disconnect')}
        </AppButton>
      }
    />
  );
}
