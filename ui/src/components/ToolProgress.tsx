import {
  CaretDownOutlined,
  CaretRightOutlined,
  HistoryOutlined,
  SyncOutlined,
} from '@ant-design/icons';
import { Divider, Progress, Space, Switch, Tag, Typography } from 'antd';
import type React from 'react';
import { useCallback, useMemo } from 'react';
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

/** Stable style for the countdown format text inside Progress. */
const countdownFormatStyle: React.CSSProperties = { fontSize: 9 };

const FULL_WIDTH_STYLE: React.CSSProperties = { width: '100%' };
const AUTO_SCROLL_BAR_STYLE: React.CSSProperties = {
  width: '100%',
  justifyContent: 'flex-end',
};
const DIVIDER_STYLE: React.CSSProperties = { margin: '6px 0' };
const SIMPLEBAR_MAX_HEIGHT_STYLE: React.CSSProperties = { maxHeight: '32vh' };
const FONT_SIZE_10_STYLE: React.CSSProperties = { fontSize: 10 };
const FONT_SIZE_12_STYLE: React.CSSProperties = { fontSize: 12 };
const REQUEST_RESPONSE_LABEL_STYLE: React.CSSProperties = {
  fontSize: 11,
  textTransform: 'uppercase',
  letterSpacing: 1,
};
const CARET_RIGHT_MUTED_STYLE: React.CSSProperties = {
  fontSize: 10,
  color: 'var(--text-muted)',
};
const CARET_DOWN_COLLAPSE_STYLE: React.CSSProperties = {
  fontSize: 10,
  color: 'var(--text-muted)',
  cursor: 'pointer',
};
const PROGRESS_MARGIN_TOP_STYLE: React.CSSProperties = { marginTop: 4 };
const ENTRY_MARGIN_BOTTOM_4: React.CSSProperties = { marginBottom: 4 };
const ENTRY_MARGIN_BOTTOM_6: React.CSSProperties = { marginBottom: 6 };
const JSON_STYLE: React.CSSProperties = {
  margin: '4px 0 0',
  padding: 8,
  background: 'rgba(0,0,0,0.25)',
  borderRadius: 4,
  fontSize: 11,
  whiteSpace: 'pre-wrap',
  wordBreak: 'break-all',
};

/** Format function for the Progress countdown circle. */
function formatCountdown(remainingSec: number | null): React.ReactNode {
  return <span style={countdownFormatStyle}>{remainingSec}</span>;
}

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

interface ToolProgressEntryItemProps {
  entry: ToolProgressEntry;
  t: (key: string) => string;
  nowMs: number;
  expandedCollapsedToolKeys: string[];
  setExpandedCollapsedToolKeys: React.Dispatch<React.SetStateAction<string[]>>;
}

function ToolProgressEntryItem({
  entry,
  t,
  nowMs,
  expandedCollapsedToolKeys,
  setExpandedCollapsedToolKeys,
}: ToolProgressEntryItemProps): React.ReactElement {
  const hasTransfer = entry.totalBytes > 0;
  const isCompleted = entry.stage === 'completed';
  const remainingMs =
    isCompleted && entry.completedAt
      ? Math.max(0, entry.completedAt + TOOL_PROGRESS_RETENTION_MS_UI - nowMs)
      : null;
  const remainingSec = remainingMs !== null ? Math.ceil(remainingMs / 1000) : null;
  const countdownPct =
    remainingMs !== null ? (remainingMs / TOOL_PROGRESS_RETENTION_MS_UI) * 100 : null;
  const entryKey = `${entry.invocationId}-${entry.toolName}`;
  const isCollapsed = remainingMs !== null && remainingMs === 0;
  const isManuallyExpanded = expandedCollapsedToolKeys.includes(entryKey);
  const ts = formatTimestamp(entry.startedAt);

  const entrySpaceStyle = !isCollapsed && hasTransfer ? ENTRY_MARGIN_BOTTOM_6 : ENTRY_MARGIN_BOTTOM_4;

  const countdownFormat = useCallback(() => formatCountdown(remainingSec), [remainingSec]);

  const onCollapseClick = useCallback(() => {
    console.debug('[ToolProgress] action: collapse expanded entry: ', entryKey);
    setExpandedCollapsedToolKeys((prev) => prev.filter((k) => k !== entryKey));
  }, [entryKey, setExpandedCollapsedToolKeys]);

  if (isCollapsed && !isManuallyExpanded) {
    return (
      <button
        type="button"
        key={entryKey}
        className="tool-calls-collapsed-entry"
        onClick={() => {
          console.debug('[ToolProgress] action: expand collapsed entry: ', entryKey);
          setExpandedCollapsedToolKeys((prev) => [...prev, entryKey]);
        }}
      >
        <Space size={8} wrap>
          <Typography.Text code>{entry.toolName}</Typography.Text>
          <Tag color="green">{t('ran')}</Tag>
          <Typography.Text type="secondary" style={FONT_SIZE_10_STYLE}>
            {ts.date} {ts.time}
          </Typography.Text>
          <CaretRightOutlined style={CARET_RIGHT_MUTED_STYLE} />
        </Space>
      </button>
    );
  }

  return (
    <div key={entryKey}>
      <Space size={8} wrap style={entrySpaceStyle}>
        <Typography.Text code>{entry.toolName}</Typography.Text>
        {isCompleted ? (
          <Tag color="green">{t('ran')}</Tag>
        ) : (
          <Tag color="processing" icon={<SyncOutlined spin />}>
            {t('running')}
          </Tag>
        )}
        <Typography.Text type="secondary" style={FONT_SIZE_10_STYLE}>
          {ts.date} {ts.time}
        </Typography.Text>
        {isCompleted && countdownPct !== null && !isCollapsed && (
          <Progress
            type="circle"
            percent={countdownPct}
            size={28}
            format={countdownFormat}
            strokeColor="#f59e0b"
            trailColor="rgba(200,200,200,0.15)"
          />
        )}
        {isCollapsed && isManuallyExpanded ? (
          <CaretDownOutlined style={CARET_DOWN_COLLAPSE_STYLE} onClick={onCollapseClick} />
        ) : null}
      </Space>
      {hasTransfer ? (
        <div>
          <Typography.Text type="secondary" style={FONT_SIZE_12_STYLE}>
            {(entry.transferredBytes / 1048576).toFixed(2)} /{' '}
            {(entry.totalBytes / 1048576).toFixed(2)} {t('unitMegabytes')}
          </Typography.Text>
          <Progress
            percent={Math.round((entry.transferredBytes / entry.totalBytes) * 100)}
            size="small"
            style={PROGRESS_MARGIN_TOP_STYLE}
          />
        </div>
      ) : (
        <div>
          {entry.requestArgs && Object.keys(entry.requestArgs).length > 0 && (
            <div>
              <Typography.Text type="secondary" style={REQUEST_RESPONSE_LABEL_STYLE}>
                {t('request')}
              </Typography.Text>
              <SimpleBar forceVisible="x" autoHide={false}>
                <pre style={JSON_STYLE}>{formatJson(entry.requestArgs)}</pre>
              </SimpleBar>
            </div>
          )}
          {entry.responseResult && Object.keys(entry.responseResult).length > 0 && (
            <div
              style={{
                marginTop:
                  entry.requestArgs && Object.keys(entry.requestArgs).length > 0 ? 8 : 0,
              }}
            >
              <Typography.Text type="secondary" style={REQUEST_RESPONSE_LABEL_STYLE}>
                {t('response')}
              </Typography.Text>
              <SimpleBar forceVisible="x" autoHide={false}>
                <pre style={JSON_STYLE}>{formatJson(entry.responseResult)}</pre>
              </SimpleBar>
            </div>
          )}
        </div>
      )}
    </div>
  );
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
  const onAutoScrollChange = useCallback(
    (checked: boolean) => {
      console.debug('[ToolProgress] action: toggle auto-scroll', { enabled: checked });
      setAutoScrollEnabled(checked);
      if (checked) {
        requestAnimationFrame(scrollToolProgressToBottom);
      }
    },
    [setAutoScrollEnabled, scrollToolProgressToBottom],
  );

  const scrollableNodeProps = useMemo(
    () => ({ onScroll: onToolProgressScroll }),
    [onToolProgressScroll],
  );

  if (!toolProgress || toolProgress.length === 0) {
    return null;
  }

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
      <Space direction="vertical" size={10} style={FULL_WIDTH_STYLE}>
        <Space style={AUTO_SCROLL_BAR_STYLE} wrap>
          <Space size={8}>
            <Typography.Text>{t('autoScroll')}</Typography.Text>
            <Switch
              size="small"
              checked={autoScrollEnabled}
              onChange={onAutoScrollChange}
              checkedChildren={t('on')}
              unCheckedChildren={t('off')}
            />
          </Space>
        </Space>

        <Divider style={DIVIDER_STYLE} />

        <SimpleBar
          ref={toolProgressSimpleBarRef}
          style={SIMPLEBAR_MAX_HEIGHT_STYLE}
          autoHide={false}
          scrollableNodeProps={scrollableNodeProps}
        >
          <Space direction="vertical" size={12} style={FULL_WIDTH_STYLE}>
            {toolProgress.map((entry) => (
              <ToolProgressEntryItem
                key={`${entry.invocationId}-${entry.toolName}`}
                entry={entry}
                t={t}
                nowMs={nowMs}
                expandedCollapsedToolKeys={expandedCollapsedToolKeys}
                setExpandedCollapsedToolKeys={setExpandedCollapsedToolKeys}
              />
            ))}
          </Space>
        </SimpleBar>
      </Space>
    </CollapsibleSection>
  );
}
