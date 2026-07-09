import {
  CaretDownOutlined,
  CaretRightOutlined,
  HistoryOutlined,
  SyncOutlined,
} from '@ant-design/icons';
import { Divider, Progress, Space, Switch, Tag, Typography } from 'antd';
import type React from 'react';
import type SimpleBarCore from 'simplebar-core';
import SimpleBar from 'simplebar-react';
import type { ToolProgressEntry } from '../types.js';
import { formatJson } from '../utils/formatHelpers.js';
import { CollapsibleSection } from './CollapsibleSection.js';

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
  /** Whether auto-scrolling of the tool progress list is enabled. */
  autoScrollEnabled: boolean;
  setAutoScrollEnabled: React.Dispatch<React.SetStateAction<boolean>>;
  /** Ref to the tool progress SimpleBar instance for scroll control. */
  toolProgressSimpleBarRef: React.RefObject<SimpleBarCore | null>;
  /** Scroll handler attached to the tool progress scrollable node. */
  onToolProgressScroll: (event: Event) => void;
  /** Callback that scrolls the tool progress list to the bottom. */
  scrollToolProgressToBottom: () => void;
  /** Whether the section body is currently collapsed. */
  collapsed: boolean;
  /** Callback invoked when the user clicks the collapse/expand toggle. */
  onToggleCollapse: () => void;
}

/** Retention window (ms) for completed tool progress entries in the UI. */
const TOOL_PROGRESS_RETENTION_MS_UI = 15000;

/**
 * Formats a timestamp (ms) as a localized date+time string.
 *
 * @param ms - The timestamp in milliseconds.
 * @returns An object with `date` and `time` localized strings.
 */
function formatTimestamp(ms: number): { date: string; time: string } {
  const d = new Date(ms);
  return {
    date: d.toLocaleDateString(),
    time: d.toLocaleTimeString(),
  };
}

/**
 * Tool calls history section of the admin UI.
 *
 * Renders a scrollable list of tool progress entries. Each entry shows
 * the tool name, a running/completed status tag, the invocation timestamp,
 * an optional file transfer progress bar or request/response JSON, and a
 * circular countdown timer for completed entries. When a countdown reaches
 * zero the entry collapses to just the tool name and can be manually
 * re-expanded by the user.
 *
 * Includes an Auto Scroll toggle (same pattern as the Diagnostics console):
 * when enabled, the list automatically scrolls to the bottom as new entries
 * arrive. Scrolling away from the bottom disables auto-scroll; scrolling
 * back re-enables it.
 *
 * @param props - The {@link ToolProgressProps} for the component.
 * @returns The tool calls history card element, or `null` when there are no entries.
 */
export function ToolProgress({
  t,
  toolProgress,
  nowMs,
  expandedCollapsedToolKeys,
  setExpandedCollapsedToolKeys,
  autoScrollEnabled,
  setAutoScrollEnabled,
  toolProgressSimpleBarRef,
  onToolProgressScroll,
  scrollToolProgressToBottom,
  collapsed,
  onToggleCollapse,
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
    wordBreak: 'break-all',
  };

  return (
    <CollapsibleSection
      className="stacked-section tool-calls-history-card"
      title={
        <Space>
          <HistoryOutlined className="section-title-icon section-title-icon-history" />
          {t('toolCallsHistory')}
        </Space>
      }
      collapsed={collapsed}
      onToggle={onToggleCollapse}
      t={t}
    >
      <Space direction="vertical" size={10} style={{ width: '100%' }}>
        <Space style={{ width: '100%', justifyContent: 'flex-end' }} wrap>
          <Space size={8}>
            <Typography.Text>{t('autoScroll')}</Typography.Text>
            <Switch
              size="small"
              checked={autoScrollEnabled}
              // biome-ignore lint/performance/noJsxPropsBind: component has early return before hooks, cannot use useCallback
              onChange={(checked) => {
                setAutoScrollEnabled(checked);
                if (checked) {
                  requestAnimationFrame(scrollToolProgressToBottom);
                }
              }}
              checkedChildren={t('on')}
              unCheckedChildren={t('off')}
            />
          </Space>
        </Space>

        <Divider style={{ margin: '6px 0' }} />

        <SimpleBar
          ref={toolProgressSimpleBarRef}
          style={{ maxHeight: '32vh' }}
          autoHide={false}
          scrollableNodeProps={{ onScroll: onToolProgressScroll }}
        >
          <Space direction="vertical" size={12} style={{ width: '100%' }}>
            {/* biome-ignore lint/complexity/noExcessiveCognitiveComplexity: tool progress entry renderer with transfer tracking and countdown timers */}
            {toolProgress.map((entry) => {
              const hasTransfer = entry.totalBytes > 0;
              const isCompleted = entry.stage === 'completed';
              const remainingMs =
                isCompleted && entry.completedAt
                  ? Math.max(0, entry.completedAt + TOOL_PROGRESS_RETENTION_MS_UI - nowMs)
                  : null;
              const remainingSec = remainingMs !== null ? Math.ceil(remainingMs / 1000) : null;
              const countdownPct =
                remainingMs !== null ? (remainingMs / TOOL_PROGRESS_RETENTION_MS_UI) * 100 : null;
              // When countdown reaches 0, collapse the entry: hide counter
              // and request/response, leaving only the tool name.
              // User can manually re-expand collapsed entries.
              const entryKey = `${entry.invocationId}-${entry.toolName}`;
              const isCollapsed = remainingMs !== null && remainingMs === 0;
              const isManuallyExpanded = expandedCollapsedToolKeys.includes(entryKey);
              const ts = formatTimestamp(entry.startedAt);

              // When collapsed and not manually expanded, show only the tool name
              // with a clickable header to re-expand.
              if (isCollapsed && !isManuallyExpanded) {
                return (
                  <button
                    type="button"
                    key={entryKey}
                    className="tool-calls-collapsed-entry"
                    // biome-ignore lint/performance/noJsxPropsBind: handler depends on loop variable entryKey
                    onClick={() => setExpandedCollapsedToolKeys((prev) => [...prev, entryKey])}
                  >
                    <Space size={8} wrap>
                      <Typography.Text code>{entry.toolName}</Typography.Text>
                      <Tag color="green">{t('ran')}</Tag>
                      <Typography.Text type="secondary" style={{ fontSize: 10 }}>
                        {ts.date} {ts.time}
                      </Typography.Text>
                      <CaretRightOutlined style={{ fontSize: 10, color: 'var(--text-muted)' }} />
                    </Space>
                  </button>
                );
              }

              return (
                <div key={entryKey}>
                  <Space
                    size={8}
                    wrap
                    style={{ marginBottom: isCollapsed ? 4 : hasTransfer ? 6 : 4 }}
                  >
                    <Typography.Text code>{entry.toolName}</Typography.Text>
                    {isCompleted ? (
                      <Tag color="green">{t('ran')}</Tag>
                    ) : (
                      <Tag color="processing" icon={<SyncOutlined spin />}>
                        {t('running')}
                      </Tag>
                    )}
                    <Typography.Text type="secondary" style={{ fontSize: 10 }}>
                      {ts.date} {ts.time}
                    </Typography.Text>
                    {isCompleted && countdownPct !== null && !isCollapsed && (
                      <Progress
                        type="circle"
                        percent={countdownPct}
                        size={28}
                        // biome-ignore lint/performance/noJsxPropsBind: format function depends on loop variable remainingSec
                        format={() => <span style={{ fontSize: 9 }}>{remainingSec}</span>}
                        strokeColor="#f59e0b"
                        trailColor="rgba(200,200,200,0.15)"
                      />
                    )}
                    {isCollapsed && isManuallyExpanded ? (
                      <CaretDownOutlined
                        style={{ fontSize: 10, color: 'var(--text-muted)', cursor: 'pointer' }}
                        // biome-ignore lint/performance/noJsxPropsBind: handler depends on loop variable entryKey
                        onClick={() =>
                          setExpandedCollapsedToolKeys((prev) => prev.filter((k) => k !== entryKey))
                        }
                      />
                    ) : null}
                  </Space>
                  {hasTransfer ? (
                    <div>
                      <Typography.Text type="secondary" style={{ fontSize: 12 }}>
                        {(entry.transferredBytes / 1048576).toFixed(2)} /{' '}
                        {(entry.totalBytes / 1048576).toFixed(2)} {t('unitMegabytes')}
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
                          <Typography.Text
                            type="secondary"
                            style={{ fontSize: 11, textTransform: 'uppercase', letterSpacing: 1 }}
                          >
                            {t('request')}
                          </Typography.Text>
                          <SimpleBar forceVisible="x" autoHide={false}>
                            <pre style={jsonStyle}>{formatJson(entry.requestArgs)}</pre>
                          </SimpleBar>
                        </div>
                      )}
                      {entry.responseResult && Object.keys(entry.responseResult).length > 0 && (
                        <div
                          style={{
                            marginTop:
                              entry.requestArgs && Object.keys(entry.requestArgs).length > 0
                                ? 8
                                : 0,
                          }}
                        >
                          <Typography.Text
                            type="secondary"
                            style={{ fontSize: 11, textTransform: 'uppercase', letterSpacing: 1 }}
                          >
                            {t('response')}
                          </Typography.Text>
                          <SimpleBar forceVisible="x" autoHide={false}>
                            <pre style={jsonStyle}>{formatJson(entry.responseResult)}</pre>
                          </SimpleBar>
                        </div>
                      )}
                    </div>
                  )}
                </div>
              );
            })}
          </Space>
        </SimpleBar>
      </Space>
    </CollapsibleSection>
  );
}
