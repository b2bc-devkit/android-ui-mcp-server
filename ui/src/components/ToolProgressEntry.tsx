/**
 * `ToolProgressEntryItem` — one entry in the tool-calls history list.
 *
 * Running entries show a spinner tag; completed entries show a circular
 * countdown and collapse to a single row once the retention window elapses
 * (re-expandable by the user).
 */

import { CaretDownOutlined, CaretRightOutlined, SyncOutlined } from '@ant-design/icons';
import { Progress, Space, Tag, Typography } from 'antd';
import type React from 'react';
import { useCallback } from 'react';
import { useNowUntil } from '../hooks/useNowUntil.js';
import type { ToolProgressEntry } from '../types.js';
import { JsonPayload } from './ui/index.js';

/** Retention window (ms) for completed tool progress entries in the UI. */
const TOOL_PROGRESS_RETENTION_MS_UI = 15000;

/** Stable style for the countdown format text inside Progress. */
const COUNTDOWN_FORMAT_STYLE: React.CSSProperties = { fontSize: 9 };
const FONT_SIZE_10_STYLE: React.CSSProperties = { fontSize: 10 };
const FONT_SIZE_12_STYLE: React.CSSProperties = { fontSize: 12 };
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
const PAYLOAD_STACKED_STYLE: React.CSSProperties = { marginTop: 8 };
const PAYLOAD_FIRST_STYLE: React.CSSProperties = { marginTop: 0 };

/** Format function for the Progress countdown circle. */
function formatCountdown(remainingSec: number | null): React.ReactNode {
  return <span style={COUNTDOWN_FORMAT_STYLE}>{remainingSec}</span>;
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

/**
 * Props for the {@link ToolProgressEntryItem} component.
 */
export interface ToolProgressEntryItemProps {
  /** The progress entry to render. */
  entry: ToolProgressEntry;
  /** Translation function for the active locale. */
  t: (key: string) => string;
  /** Keys of entries the user has manually re-expanded. */
  expandedCollapsedToolKeys: string[];
  setExpandedCollapsedToolKeys: React.Dispatch<React.SetStateAction<string[]>>;
}

/**
 * Renders one tool progress entry.
 *
 * @param props - The {@link ToolProgressEntryItemProps} for the component.
 * @returns The entry element.
 */
export function ToolProgressEntryItem({
  entry,
  t,
  expandedCollapsedToolKeys,
  setExpandedCollapsedToolKeys,
}: ToolProgressEntryItemProps): React.ReactElement {
  const hasTransfer = entry.totalBytes > 0;
  const isCompleted = entry.stage === 'completed';
  const retentionDeadlineMs =
    isCompleted && entry.completedAt ? entry.completedAt + TOOL_PROGRESS_RETENTION_MS_UI : null;
  const nowMs = useNowUntil(retentionDeadlineMs);
  const remainingMs =
    retentionDeadlineMs !== null ? Math.max(0, retentionDeadlineMs - nowMs) : null;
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

  const onExpandClick = useCallback(() => {
    console.debug('[ToolProgress] action: expand collapsed entry: ', entryKey);
    setExpandedCollapsedToolKeys((prev) => [...prev, entryKey]);
  }, [entryKey, setExpandedCollapsedToolKeys]);

  if (isCollapsed && !isManuallyExpanded) {
    return (
      <button
        type="button"
        className="tool-calls-collapsed-entry"
        onClick={onExpandClick}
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

  const hasRequestArgs = !!entry.requestArgs && Object.keys(entry.requestArgs).length > 0;
  const hasResponse = !!entry.responseResult && Object.keys(entry.responseResult).length > 0;

  return (
    <div>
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
          {hasRequestArgs && (
            <JsonPayload label={t('request')} value={entry.requestArgs} />
          )}
          {hasResponse && (
            <JsonPayload
              label={t('response')}
              value={entry.responseResult}
              style={hasRequestArgs ? PAYLOAD_STACKED_STYLE : PAYLOAD_FIRST_STYLE}
            />
          )}
        </div>
      )}
    </div>
  );
}
