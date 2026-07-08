import type React from 'react';
import { useMemo } from 'react';
import { Collapse, Skeleton, Space, Tag, Typography } from 'antd';
import { CaretRightOutlined, ToolOutlined } from '@ant-design/icons';
import SimpleBar from 'simplebar-react';
import { CollapsibleSection } from './CollapsibleSection.js';
import { MarkdownRenderer } from './MarkdownRenderer.js';
import type { ActiveTool } from '../types.js';

/**
 * Props for the {@link ToolsList} component.
 */
export interface ToolsListProps {
  /** Translation function keyed by UI string key. */
  t: (key: string) => string;
  /** List of active MCP tools to render. */
  activeTools: ActiveTool[];
  /** Keys of currently expanded tool collapse panels. */
  expandedToolKeys: string[];
  setExpandedToolKeys: React.Dispatch<React.SetStateAction<string[]>>;
  /** Cache of Markdown documentation keyed by tool name (`null` = loading/none). */
  toolMdCache: Record<string, string | null>;
  /** Whether the section body is currently collapsed. */
  collapsed: boolean;
  /** Callback invoked when the user clicks the collapse/expand toggle. */
  onToggleCollapse: () => void;
}

/**
 * Tools section of the admin UI.
 *
 * Renders a collapsible list of all active MCP tools. Each tool panel
 * shows its Markdown documentation (with a skeleton loading state while
 * fetching, and the server-provided description as a last-resort fallback),
 * the last call's request/response
 * payload (rendering screenshots inline when detected), and the full
 * invocation history with per-call success/failure status, timing, and
 * agent labels.
 *
 * @param props - The {@link ToolsListProps} for the component.
 * @returns The tools card element.
 */
export function ToolsList({
  t,
  activeTools,
  expandedToolKeys,
  setExpandedToolKeys,
  toolMdCache,
  collapsed,
  onToggleCollapse
}: ToolsListProps): React.ReactElement {
  const toolCollapseItems = useMemo(() => (
    activeTools.map((tool) => {
      const hasResult = !!tool.lastResult && Object.keys(tool.lastResult).length > 0;
      const hasLastRequestArgs = !!tool.lastRequestArgs && Object.keys(tool.lastRequestArgs).length > 0;
      const hasHistory = Array.isArray(tool.invocationHistory) && tool.invocationHistory.length > 0;

      const jsonPreStyle: React.CSSProperties = {
        marginTop: 4,
        padding: 8,
        background: 'rgba(0,0,0,0.25)',
        borderRadius: 4,
        fontSize: 11,
        whiteSpace: 'pre-wrap',
        wordBreak: 'break-all'
      };

      const lastResultNode = (hasLastRequestArgs || hasResult) ? (() => {
        const result = tool.lastResult as Record<string, unknown> | undefined;
        // Detect screenshot result: has a top-level base64 string
        const base64 = typeof result?.base64 === 'string' ? result.base64
          : typeof (result?.result as Record<string, unknown> | undefined)?.base64 === 'string'
            ? (result!.result as Record<string, unknown>).base64 as string
            : null;
        return (
          <div style={{ marginTop: 8 }}>
            <Typography.Text type="secondary" style={{ fontSize: 11, textTransform: 'uppercase', letterSpacing: 1 }}>
              {t('lastCall')}
            </Typography.Text>
            {hasLastRequestArgs && (
              <div style={{ marginTop: 4 }}>
                <Typography.Text type="secondary" style={{ fontSize: 10, textTransform: 'uppercase', letterSpacing: 1, opacity: 0.7 }}>
                  {t('request')}
                </Typography.Text>
                <SimpleBar forceVisible="x" autoHide={false}>
                  <pre style={jsonPreStyle}>{JSON.stringify(tool.lastRequestArgs, null, 2)}</pre>
                </SimpleBar>
              </div>
            )}
            {hasResult && (
              <div style={{ marginTop: hasLastRequestArgs ? 8 : 4 }}>
                <Typography.Text type="secondary" style={{ fontSize: 10, textTransform: 'uppercase', letterSpacing: 1, opacity: 0.7 }}>
                  {t('response')}
                </Typography.Text>
                {base64 ? (
                  <div style={{ marginTop: 4 }}>
                    <img
                      src={`data:image/png;base64,${base64}`}
                      alt={t('screenshotAlt')}
                      style={{ maxWidth: '100%', borderRadius: 4, border: '1px solid rgba(255,255,255,0.1)' }}
                    />
                  </div>
                ) : (
                  <SimpleBar forceVisible="x" autoHide={false}>
                    <pre style={jsonPreStyle}>{JSON.stringify(result, null, 2)}</pre>
                  </SimpleBar>
                )}
              </div>
            )}
          </div>
        );
      })() : null;

      const historyNode = hasHistory ? (
        <div style={{ marginTop: 8 }}>
          <Typography.Text type="secondary" style={{ fontSize: 11, textTransform: 'uppercase', letterSpacing: 1 }}>
            {t('callHistory')}
          </Typography.Text>
          <Collapse
            size="small"
            style={{ marginTop: 4 }}
            expandIcon={({ isActive }) => (
              <CaretRightOutlined rotate={isActive ? 90 : 0} style={{ fontSize: 11 }} />
            )}
            items={(tool.invocationHistory ?? []).map((record) => ({
              key: record.invocationId,
              label: (
                <div style={{ display: 'flex', alignItems: 'center', gap: 6 }}>
                  <Tag color={record.success ? 'green' : 'red'} style={{ margin: 0, fontSize: 10 }}>
                    {record.success ? t('ok') : t('err')}
                  </Tag>
                  <Typography.Text style={{ fontSize: 11 }}>
                    {new Date(record.startedAt).toLocaleTimeString()}
                  </Typography.Text>
                  <Typography.Text type="secondary" style={{ fontSize: 11 }}>
                    {record.elapsedMs}{t('unitMilliseconds')}
                  </Typography.Text>
                  {record.agentLabel && (
                    <Typography.Text type="secondary" style={{ fontSize: 11, marginLeft: 'auto' }}>
                      {record.agentLabel}
                    </Typography.Text>
                  )}
                </div>
              ),
              children: (() => {
                const hasReqArgs = !!record.requestArgs && Object.keys(record.requestArgs).length > 0;
                const hasRes = !!record.result && Object.keys(record.result).length > 0;
                const histItemStyle: React.CSSProperties = {
                  margin: 0,
                  padding: 6,
                  background: 'rgba(0,0,0,0.25)',
                  borderRadius: 4,
                  fontSize: 11,
                  whiteSpace: 'pre-wrap',
                  wordBreak: 'break-all'
                };
                if (!hasReqArgs && !hasRes) {
                  return <Typography.Text type="secondary" style={{ fontSize: 11 }}>{t('noData')}</Typography.Text>;
                }
                return (
                  <div>
                    {hasReqArgs && (
                      <div>
                        <Typography.Text type="secondary" style={{ fontSize: 10, textTransform: 'uppercase', letterSpacing: 1, opacity: 0.7 }}>{t('request')}</Typography.Text>
                        <SimpleBar forceVisible="x" autoHide={false}>
                          <pre style={histItemStyle}>{JSON.stringify(record.requestArgs, null, 2)}</pre>
                        </SimpleBar>
                      </div>
                    )}
                    {hasRes && (
                      <div style={{ marginTop: hasReqArgs ? 8 : 0 }}>
                        <Typography.Text type="secondary" style={{ fontSize: 10, textTransform: 'uppercase', letterSpacing: 1, opacity: 0.7 }}>{t('response')}</Typography.Text>
                        <SimpleBar forceVisible="x" autoHide={false}>
                          <pre style={histItemStyle}>{JSON.stringify(record.result, null, 2)}</pre>
                        </SimpleBar>
                      </div>
                    )}
                  </div>
                );
              })()
            }))}
          />
        </div>
      ) : null;

      return {
        key: tool.name,
        label: (
          <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', width: '100%' }}>
            <Typography.Text code>{tool.name}</Typography.Text>
            <div style={{ display: 'flex', alignItems: 'center', gap: 6, marginRight: 10 }}>
              {tool.activeInvocations > 0 && <Tag color="blue">{t('countPrefix')}{tool.activeInvocations}</Tag>}
              <Tag color={tool.inUse ? 'green' : 'default'}>{tool.inUse ? t('inUse') : t('idle')}</Tag>
            </div>
          </div>
        ),
        children: (
          <div>
            {toolMdCache[tool.name] === undefined ? (
              <Skeleton active paragraph={{ rows: 4 }} />
            ) : toolMdCache[tool.name] ? (
              <div className="tool-md-description">
                <MarkdownRenderer>{toolMdCache[tool.name] as string}</MarkdownRenderer>
              </div>
            ) : (
              <Typography.Paragraph style={{ marginBottom: 0 }}>
                {tool.description || t('noDescription')}
              </Typography.Paragraph>
            )}
            {lastResultNode}
            {historyNode}
          </div>
        )
      };
    })
  ), [activeTools, toolMdCache, t]);

  return (
    <CollapsibleSection
      className="stacked-section"
      title={(
        <Space>
          <ToolOutlined className="section-title-icon section-title-icon-tools" />
          {t('tools')}
        </Space>
      )}
      collapsed={collapsed}
      onToggle={onToggleCollapse}
      t={t}
    >
      <Space direction="vertical" size={10} style={{ width: '100%' }}>
        {activeTools.length === 0
          ? <Typography.Text type="secondary">{t('noTools')}</Typography.Text>
          : (
            <Collapse
              size="small"
              items={toolCollapseItems}
              activeKey={expandedToolKeys}
              onChange={(keys) => {
                const normalized = Array.isArray(keys) ? keys : [keys];
                setExpandedToolKeys(normalized.map((key) => String(key)));
              }}
              expandIconPosition="end"
              expandIcon={({ isActive }) => (
                <CaretRightOutlined rotate={isActive ? 90 : 0} style={{ fontSize: 12 }} />
              )}
            />
          )}
      </Space>
    </CollapsibleSection>
  );
}
