/**
 * AI agents list component for the admin UI.
 *
 * Renders the "AI agents" section as dense rows sharing the sessions' visual
 * language. Per the design audit the hierarchy is inverted: the unique
 * connection id is the row title, while client name / state / invocation
 * count form a dim metadata line underneath. Idle agents stay monochrome —
 * color only appears while an agent is actively running tools — and the
 * disconnect action is a quiet icon that turns red only on hover.
 */
import { Tag } from 'antd';
import type React from 'react';
import { memo, useCallback } from 'react';
import type { AiAgent } from '../types.js';
import {
  Codicon,
  CollapsibleSection,
  EmptyText,
  IconButton,
  ListRow,
  SectionTitle,
  StatusDot,
} from './ui/index.js';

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
export const AgentsList = memo(({
  t,
  aiAgents,
  collapsed,
  onToggleCollapse,
  onDisconnectAgent,
  sessionActionInFlight,
}: AgentsListProps): React.ReactElement => {
  return (
    <CollapsibleSection
      className="stacked-section"
      title={
        <SectionTitle icon={<Codicon name="robot" />} iconTone="agents">
          {t('aiAgents')}
        </SectionTitle>
      }
      collapsed={collapsed}
      onToggle={onToggleCollapse}
      extra={
        aiAgents.length > 0 ? (
          <span className="section-count-pill">{aiAgents.length}</span>
        ) : null
      }
      t={t}
    >
      <div className="agent-list">
        {aiAgents.length === 0 && <EmptyText>{t('noAgents')}</EmptyText>}
        {aiAgents.map((agent) => (
          <AgentRow
            key={agent.id}
            agent={agent}
            t={t}
            onDisconnectAgent={onDisconnectAgent}
            sessionActionInFlight={sessionActionInFlight}
          />
        ))}
      </div>
    </CollapsibleSection>
  );
});

interface AgentRowProps {
  agent: AiAgent;
  t: (key: string) => string;
  onDisconnectAgent: (id: string) => void;
  sessionActionInFlight: string | null;
}

function AgentRow({
  agent,
  t,
  onDisconnectAgent,
  sessionActionInFlight,
}: AgentRowProps): React.ReactElement {
  const actionKey = `disconnect-agent:${agent.id}`;
  const handleDisconnect = useCallback(() => {
    console.debug('[AgentsList] action: disconnect agent: ', agent.id);
    onDisconnectAgent(agent.id);
  }, [agent.id, onDisconnectAgent]);

  const stateLabel = agent.inUse ? t('inUse') : t('idle');
  const meta = `${agent.label} • ${stateLabel}`;

  return (
    <ListRow
      className={`agent-row${agent.inUse ? ' is-active' : ' is-idle'}`}
      icon={<Codicon name="robot" className="agent-row-icon" />}
      title={
        <>
          <span className="agent-row-id">{agent.id}</span>
          <StatusDot status={agent.inUse ? 'on' : 'off'} title={stateLabel} />
        </>
      }
      subtitle={
        <>
          <span>{meta}</span>
          {agent.activeTools.length > 0 ? (
            <span className="agent-row-tools">
              {agent.activeTools.map((toolName) => (
                <Tag key={`${agent.id}:${toolName}`} color="geekblue">
                  {toolName}
                </Tag>
              ))}
            </span>
          ) : null}
        </>
      }
      actions={
        <>
          <span className="agent-calls-pill">
            {agent.activeInvocations} {t('agentCalls')}
          </span>
          <IconButton
            tone="danger"
            icon={<Codicon name="debug-disconnect" />}
            onClick={handleDisconnect}
            loading={sessionActionInFlight === actionKey}
            disabled={sessionActionInFlight !== null}
            title={t('disconnect')}
          />
        </>
      }
    />
  );
}
