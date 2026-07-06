import type React from 'react';
import { Card, Progress, Space, Tag, Typography } from 'antd';
import { SyncOutlined } from '@ant-design/icons';
import SimpleBar from 'simplebar-react';
import type { ToolProgressEntry } from '../types.js';
import { formatJson } from '../utils/formatHelpers.js';

/**
 * Props for the {@link ToolProgress} component.
 */
export interface ToolProgressProps {
  /** Translation function keyed by UI string key. */
  t: (key: string) => string;
  /** Tool progress entries to render, or undefined when none exist. */
  toolProgress?: ToolProgressEntry[];
  /** Current timestamp (ms) used for countdown calculations. */
  nowMs: number;
  /** Keys of tool entries that the user has manually re-expanded. */
  expandedCollapsedToolKeys: string[];
  setExpandedCollapsedToolKeys: React.Dispatch<React.SetStateAction<string[]>>;
}

/** Retention window (ms) for completed tool progress entries in the UI. */
const TOOL_PROGRESS_RETENTION_MS_UI = 15000;

/**
 * Tool calls history section of the admin UI.
 *
 * Renders a scrollable list of tool progress entries. Each entry shows
 * the tool name, a running/completed status tag, an optional file
 * transfer progress bar or request/response JSON, and a circular
 * countdown timer for completed entries. When a countdown reaches zero
 * the entry collapses to just the tool name and can be manually
 * re-expanded by the user.
 *
 * @param props - The {@link ToolProgressProps} for the component.
 * @returns The tool calls history card element, or `null` when there are no entries.
 */
export function ToolProgress({
  t,
  toolProgress,
  nowMs,
  expandedCollapsedToolKeys,
  setExpandedCollapsedToolKeys
}: ToolProgressProps): React.ReactElement | null {
  if (!toolProgress || toolProgress.length === 0) {
    return null;
  }

  const jsonStyle: React.CSSProperties = {
    margin: '4px 0 0',
    padding: 8,
    background: 'rgba(0,0,0,0.25)',
    borderRadius: 4,
    fontSize: 11,
    whiteSpace: 'pre-wrap',
    wordBreak: 'break-all'
  };

  return (
    <Card className="section-card stacked-section tool-calls-history-card" title={t('toolCallsHistory')}>
      <SimpleBar style={{ maxHeight: '32vh' }} autoHide={false}>
        <Space direction="vertical" size={12} style={{ width: '100%' }}>
          {toolProgress.map((entry) => {
            const hasTransfer = entry.totalBytes > 0;
            const isCompleted = entry.stage === 'completed';
            const remainingMs = isCompleted && entry.completedAt
              ? Math.max(0, (entry.completedAt + TOOL_PROGRESS_RETENTION_MS_UI) - nowMs)
              : null;
            const remainingSec = remainingMs !== null ? Math.ceil(remainingMs / 1000) : null;
            const countdownPct = remainingMs !== null ? (remainingMs / TOOL_PROGRESS_RETENTION_MS_UI) * 100 : null;
            // When countdown reaches 0, collapse the entry: hide counter
            // and request/response, leaving only the tool name.
            // User can manually re-expand collapsed entries.
            const entryKey = `${entry.invocationId}-${entry.toolName}`;
            const isCollapsed = remainingMs !== null && remainingMs === 0;
            const isManuallyExpanded = expandedCollapsedToolKeys.includes(entryKey);

            // When collapsed and not manually expanded, show only the tool name
            // with a clickable header to re-expand.
            if (isCollapsed && !isManuallyExpanded) {
              return (
                <div
                  key={entryKey}
                  className="tool-calls-collapsed-entry"
                  onClick={() => setExpandedCollapsedToolKeys((prev) => [...prev, entryKey])}
                  role="button"
                  tabIndex={0}
                  onKeyDown={(e) => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); setExpandedCollapsedToolKeys((prev) => [...prev, entryKey]); } }}
                >
                  <Space size={8} wrap>
                    <Typography.Text code>{entry.toolName}</Typography.Text>
                    <Tag color="green">{t('ran')}</Tag>
                    <Typography.Text type="secondary" style={{ fontSize: 10 }}>▶</Typography.Text>
                  </Space>
                </div>
              );
            }

            return (
              <div key={entryKey}>
                <Space size={8} wrap style={{ marginBottom: isCollapsed ? 4 : (hasTransfer ? 6 : 4) }}>
                  <Typography.Text code>{entry.toolName}</Typography.Text>
                  {isCompleted
                    ? <Tag color="green">{t('ran')}</Tag>
                    : <Tag color="processing" icon={<SyncOutlined spin />}>{t('running')}</Tag>}
                  {isCompleted && countdownPct !== null && !isCollapsed && (
                    <Progress
                      type="circle"
                      percent={countdownPct}
                      size={28}
                      format={() => <span style={{ fontSize: 9 }}>{remainingSec}</span>}
                      strokeColor="#f59e0b"
                      trailColor="rgba(200,200,200,0.15)"
                    />
                  )}
                  {isCollapsed && isManuallyExpanded && (
                    <Typography.Text
                      type="secondary"
                      style={{ fontSize: 10, cursor: 'pointer' }}
                      onClick={() => setExpandedCollapsedToolKeys((prev) => prev.filter((k) => k !== entryKey))}
                    >
                      ▼
                    </Typography.Text>
                  )}
                </Space>
                {(hasTransfer ? (
                  <div>
                    <Typography.Text type="secondary" style={{ fontSize: 12 }}>
                      {(entry.transferredBytes / 1048576).toFixed(2)} / {(entry.totalBytes / 1048576).toFixed(2)} {t('unitMegabytes')}
                    </Typography.Text>
                    <Progress
                      percent={Math.round((entry.transferredBytes / entry.totalBytes) * 100)}
                      size="small"
                      style={{ marginTop: 4 }}
                    />
                  </div>
                ) : (
                  <div>
                    {entry.requestArgs && Object.keys(entry.requestArgs).length > 0 && (
                      <div>
                        <Typography.Text type="secondary" style={{ fontSize: 11, textTransform: 'uppercase', letterSpacing: 1 }}>
                          {t('request')}
                        </Typography.Text>
                        <SimpleBar forceVisible="x" autoHide={false}>
                          <pre style={jsonStyle}>{formatJson(entry.requestArgs)}</pre>
                        </SimpleBar>
                      </div>
                    )}
                    {entry.responseResult && Object.keys(entry.responseResult).length > 0 && (
                      <div style={{ marginTop: entry.requestArgs && Object.keys(entry.requestArgs).length > 0 ? 8 : 0 }}>
                        <Typography.Text type="secondary" style={{ fontSize: 11, textTransform: 'uppercase', letterSpacing: 1 }}>
                          {t('response')}
                        </Typography.Text>
                        <SimpleBar forceVisible="x" autoHide={false}>
                          <pre style={jsonStyle}>{formatJson(entry.responseResult)}</pre>
                        </SimpleBar>
                      </div>
                    )}
                  </div>
                ))}
              </div>
            );
          })}
        </Space>
      </SimpleBar>
    </Card>
  );
}
