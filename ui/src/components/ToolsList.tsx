import { CaretRightOutlined, ToolOutlined } from '@ant-design/icons';
import { Collapse, Skeleton, Space, Tag, Typography } from 'antd';
import type React from 'react';
import { lazy, Suspense, useCallback, useMemo } from 'react';
import SimpleBar from 'simplebar-react';
import type { ActiveTool } from '../types.js';
import { CollapsibleSection } from './CollapsibleSection.js';

// react-markdown + remark-gfm are heavy — lazy-load the renderer so it stays
// out of the initial bundle.
const MarkdownRenderer = lazy(() =>
  import('./MarkdownRenderer.js').then((m) => ({ default: m.MarkdownRenderer })),
);

const HISTORY_EXPAND_ICON_STYLE: React.CSSProperties = { fontSize: 11 };
const MAIN_EXPAND_ICON_STYLE: React.CSSProperties = { fontSize: 12 };
const FONT_SIZE_11_STYLE: React.CSSProperties = { fontSize: 11 };
const LAST_CALL_LABEL_STYLE: React.CSSProperties = {
  fontSize: 11,
  textTransform: 'uppercase',
  letterSpacing: 1,
};
const REQUEST_LABEL_STYLE: React.CSSProperties = {
  fontSize: 10,
  textTransform: 'uppercase',
  letterSpacing: 1,
  opacity: 0.7,
};
const HISTORY_COLLAPSE_STYLE: React.CSSProperties = { marginTop: 4 };
const HISTORY_TAG_STYLE: React.CSSProperties = { margin: 0, fontSize: 10 };
const AGENT_LABEL_STYLE: React.CSSProperties = { fontSize: 11, marginLeft: 'auto' };
const HISTORY_LABEL_STYLE: React.CSSProperties = { display: 'flex', alignItems: 'center', gap: 6 };
const HISTORY_NODE_MARGIN_STYLE: React.CSSProperties = { marginTop: 8 };
const FULL_WIDTH_STYLE: React.CSSProperties = { width: '100%' };
const EMPTY_TOOLS_STYLE: React.CSSProperties = { width: '100%', padding: '12px 0' };
const SKELETON_AVATAR_SQUARE: { size: 'small'; shape: 'square' } = {
  size: 'small',
  shape: 'square',
};
const SKELETON_PARAGRAPH_4: { rows: number } = { rows: 4 };
const SKELETON_TITLE_50: { width: string } = { width: '50%' };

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

/** Expand icon for the history Collapse (fontSize 11). */
function renderHistoryExpandIcon({ isActive }: { isActive?: boolean }) {
  return <CaretRightOutlined rotate={isActive ? 90 : 0} style={HISTORY_EXPAND_ICON_STYLE} />;
}

/** Expand icon for the main tools Collapse (fontSize 12). */
function renderMainExpandIcon({ isActive }: { isActive?: boolean }) {
  return <CaretRightOutlined rotate={isActive ? 90 : 0} style={MAIN_EXPAND_ICON_STYLE} />;
}

const EMPTY_HISTORY: NonNullable<ActiveTool['invocationHistory']> = [];
const HIST_ITEM_STYLE: React.CSSProperties = {
  margin: 0,
  padding: 6,
  background: 'rgba(0,0,0,0.25)',
  borderRadius: 4,
  fontSize: 11,
  whiteSpace: 'pre-wrap',
  wordBreak: 'break-all',
};

interface ToolHistoryCollapseProps {
  history: NonNullable<ActiveTool['invocationHistory']>;
  t: (key: string) => string;
}

function ToolHistoryCollapse({ history, t }: ToolHistoryCollapseProps): React.ReactElement {
  const historyItems = useMemo(
    () =>
      history.map((record) => ({
        key: record.invocationId,
        label: (
          <div style={HISTORY_LABEL_STYLE}>
            <Tag
              color={record.success ? 'green' : 'red'}
              style={HISTORY_TAG_STYLE}
            >
              {record.success ? t('ok') : t('err')}
            </Tag>
            <Typography.Text style={FONT_SIZE_11_STYLE}>
              {new Date(record.startedAt).toLocaleTimeString()}
            </Typography.Text>
            <Typography.Text type="secondary" style={FONT_SIZE_11_STYLE}>
              {record.elapsedMs}
              {t('unitMilliseconds')}
            </Typography.Text>
            {record.agentLabel ? (
              <Typography.Text
                type="secondary"
                style={AGENT_LABEL_STYLE}
              >
                {record.agentLabel}
              </Typography.Text>
            ) : null}
          </div>
        ),
        children:
          (() => {
            const hasReqArgs =
              !!record.requestArgs && Object.keys(record.requestArgs).length > 0;
            const hasRes = !!record.result && Object.keys(record.result).length > 0;
            if (!hasReqArgs && !hasRes) {
              return (
                <Typography.Text type="secondary" style={FONT_SIZE_11_STYLE}>
                  {t('noData')}
                </Typography.Text>
              );
            }
            return (
              <div>
                {hasReqArgs ? (
                  <div>
                    <Typography.Text
                      type="secondary"
                      style={REQUEST_LABEL_STYLE}
                    >
                      {t('request')}
                    </Typography.Text>
                    <SimpleBar forceVisible="x" autoHide={false}>
                      <pre style={HIST_ITEM_STYLE}>
                        {JSON.stringify(record.requestArgs, null, 2)}
                      </pre>
                    </SimpleBar>
                  </div>
                ) : null}
                {hasRes ? (
                  <div style={{ marginTop: hasReqArgs ? 8 : 0 }}>
                    <Typography.Text
                      type="secondary"
                      style={REQUEST_LABEL_STYLE}
                    >
                      {t('response')}
                    </Typography.Text>
                    <SimpleBar forceVisible="x" autoHide={false}>
                      <pre style={HIST_ITEM_STYLE}>
                        {JSON.stringify(record.result, null, 2)}
                      </pre>
                    </SimpleBar>
                  </div>
                ) : null}
              </div>
            );
          })(),
      })),
    [history, t],
  );

  return (
    <div style={HISTORY_NODE_MARGIN_STYLE}>
      <Typography.Text
        type="secondary"
        style={LAST_CALL_LABEL_STYLE}
      >
        {t('callHistory')}
      </Typography.Text>
      <Collapse
        size="small"
        style={HISTORY_COLLAPSE_STYLE}
        expandIcon={renderHistoryExpandIcon}
        items={historyItems}
      />
    </div>
  );
}

/**
 * Tools section of the admin UI.
 *
 * Renders a collapsible list of all active MCP tools. Each tool panel
 * shows its Markdown documentation with a skeleton loading state while
 * fetching. Markdown files are the sole source of truth for tool documentation.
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
  onToggleCollapse,
}: ToolsListProps): React.ReactElement {
  const onCollapseChange = useCallback(
    (keys: string | string[]) => {
      const normalized = Array.isArray(keys) ? keys : [keys];
      console.debug('[ToolsList] action: collapse change', { keys: normalized });
      // Defer the setState to avoid "Cannot update a component while
      // rendering a different component" — antd v6 Collapse may invoke
      // onChange during render when syncing the controlled activeKey.
      queueMicrotask(() => setExpandedToolKeys(normalized.map((key) => String(key))));
    },
    [setExpandedToolKeys],
  );

  const toolCollapseItems = useMemo(
    () =>
      activeTools.map((tool) => {
        const hasResult = !!tool.lastResult && Object.keys(tool.lastResult).length > 0;
        const hasLastRequestArgs =
          !!tool.lastRequestArgs && Object.keys(tool.lastRequestArgs).length > 0;
        const hasHistory =
          Array.isArray(tool.invocationHistory) && tool.invocationHistory.length > 0;

        const jsonPreStyle: React.CSSProperties = {
          marginTop: 4,
          padding: 8,
          background: 'rgba(0,0,0,0.25)',
          borderRadius: 4,
          fontSize: 11,
          whiteSpace: 'pre-wrap',
          wordBreak: 'break-all',
        };

        const lastResultNode =
          hasLastRequestArgs || hasResult
            ? (() => {
                const result = tool.lastResult as Record<string, unknown> | undefined;
                // Detect screenshot result: has a top-level base64 string
                const nestedResult = result?.result as Record<string, unknown> | undefined;
                const base64 =
                  typeof result?.base64 === 'string'
                    ? result.base64
                    : typeof nestedResult?.base64 === 'string'
                      ? (nestedResult.base64 as string)
                      : null;
                return (
                  <div style={{ marginTop: 8 }}>
                    <Typography.Text
                      type="secondary"
                      style={LAST_CALL_LABEL_STYLE}
                    >
                      {t('lastCall')}
                    </Typography.Text>
                    {hasLastRequestArgs ? (
                      <div style={{ marginTop: 4 }}>
                        <Typography.Text
                          type="secondary"
                          style={REQUEST_LABEL_STYLE}
                        >
                          {t('request')}
                        </Typography.Text>
                        <SimpleBar forceVisible="x" autoHide={false}>
                          <pre style={jsonPreStyle}>
                            {JSON.stringify(tool.lastRequestArgs, null, 2)}
                          </pre>
                        </SimpleBar>
                      </div>
                    ) : null}
                    {hasResult ? (
                      <div style={{ marginTop: hasLastRequestArgs ? 8 : 4 }}>
                        <Typography.Text
                          type="secondary"
                          style={REQUEST_LABEL_STYLE}
                        >
                          {t('response')}
                        </Typography.Text>
                        {base64 ? (
                          <div style={{ marginTop: 4 }}>
                            <img
                              src={`data:image/png;base64,${base64}`}
                              alt={t('screenshotAlt')}
                              style={{
                                maxWidth: '100%',
                                borderRadius: 4,
                              }}
                            />
                          </div>
                        ) : (
                          <SimpleBar forceVisible="x" autoHide={false}>
                            <pre style={jsonPreStyle}>{JSON.stringify(result, null, 2)}</pre>
                          </SimpleBar>
                        )}
                      </div>
                    ) : null}
                  </div>
                );
              })()
            : null;

        const historyNode = hasHistory ? (
          // oxlint-disable-next-line react/jsx-key
          <ToolHistoryCollapse history={tool.invocationHistory ?? EMPTY_HISTORY} t={t} />
        ) : null;

        return {
          key: tool.name,
          label: (
            <div
              style={{
                display: 'flex',
                alignItems: 'center',
                justifyContent: 'space-between',
                width: '100%',
              }}
            >
              <Typography.Text code>{tool.name}</Typography.Text>
              <div style={{ display: 'flex', alignItems: 'center', gap: 6, marginRight: 10 }}>
                {tool.activeInvocations > 0 && (
                  <Tag color="blue">
                    {t('countPrefix')}
                    {tool.activeInvocations}
                  </Tag>
                )}
                <Tag color={tool.inUse ? 'green' : 'default'}>
                  {tool.inUse ? t('inUse') : t('idle')}
                </Tag>
              </div>
            </div>
          ),
          children: (
            <div>
              {toolMdCache[tool.name] === undefined ? (
                <Skeleton active paragraph={SKELETON_PARAGRAPH_4} />
              ) : toolMdCache[tool.name] ? (
                <div className="tool-md-description">
                  <Suspense fallback={<Skeleton active paragraph={SKELETON_PARAGRAPH_4} />}>
                    <MarkdownRenderer>{toolMdCache[tool.name] as string}</MarkdownRenderer>
                  </Suspense>
                </div>
              ) : null}
              {lastResultNode}
              {historyNode}
            </div>
          ),
        };
      }),
    [activeTools, toolMdCache, t],
  );

  return (
    <CollapsibleSection
      className="stacked-section"
      title={
        <Space>
          <ToolOutlined className="section-title-icon section-title-icon-tools" />
          {t('tools')}
        </Space>
      }
      collapsed={collapsed}
      onToggle={onToggleCollapse}
      t={t}
    >
      <Space direction="vertical" size={10} style={FULL_WIDTH_STYLE}>
        {activeTools.length === 0 ? (
          <Space direction="vertical" size={12} style={EMPTY_TOOLS_STYLE}>
            {[0, 1, 2, 3, 4].map((i) => (
              <Skeleton
                key={i}
                active
                avatar={SKELETON_AVATAR_SQUARE}
                paragraph={false}
                title={SKELETON_TITLE_50}
              />
            ))}
          </Space>
        ) : (
          <Collapse
            size="small"
            items={toolCollapseItems}
            activeKey={expandedToolKeys}
            onChange={onCollapseChange}
            expandIconPlacement="end"
            expandIcon={renderMainExpandIcon}
          />
        )}
      </Space>
    </CollapsibleSection>
  );
}
