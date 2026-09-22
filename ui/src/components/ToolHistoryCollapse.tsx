/**
 * `ToolHistoryCollapse` — the per-tool invocation history tree shown inside
 * an expanded tool entry. Each record shows success/failure, timestamp,
 * duration, agent label, and expandable request/response payloads.
 */

import { CaretRightOutlined } from '@ant-design/icons';
import { Collapse, Tag, Typography } from 'antd';
import type React from 'react';
import { useMemo } from 'react';
import type { ActiveTool } from '../types.js';
import { JsonPayload } from './ui/index.js';

const HISTORY_EXPAND_ICON_STYLE: React.CSSProperties = { fontSize: 11 };
const FONT_SIZE_11_STYLE: React.CSSProperties = { fontSize: 11 };
const LAST_CALL_LABEL_STYLE: React.CSSProperties = {
  fontSize: 11,
  textTransform: 'uppercase',
  letterSpacing: 1,
};
const HISTORY_COLLAPSE_STYLE: React.CSSProperties = { marginTop: 4 };
const HISTORY_TAG_STYLE: React.CSSProperties = { margin: 0, fontSize: 10 };
const AGENT_LABEL_STYLE: React.CSSProperties = { fontSize: 11, marginLeft: 'auto' };
const HISTORY_LABEL_STYLE: React.CSSProperties = { display: 'flex', alignItems: 'center', gap: 6 };
const HISTORY_NODE_MARGIN_STYLE: React.CSSProperties = { marginTop: 8 };
const PAYLOAD_STACKED_STYLE: React.CSSProperties = { marginTop: 8 };
const PAYLOAD_FIRST_STYLE: React.CSSProperties = { marginTop: 0 };

/** Expand icon for the history Collapse (fontSize 11). */
function renderExpandIcon({ isActive }: { isActive?: boolean }) {
  return <CaretRightOutlined rotate={isActive ? 90 : 0} style={HISTORY_EXPAND_ICON_STYLE} />;
}

/**
 * Props for the {@link ToolHistoryCollapse} component.
 */
export interface ToolHistoryCollapseProps {
  /** Invocation history records for the tool. */
  history: NonNullable<ActiveTool['invocationHistory']>;
  /** Translation function for the active locale. */
  t: (key: string) => string;
}

/**
 * Renders the invocation history of one tool.
 *
 * @param props - The {@link ToolHistoryCollapseProps} for the component.
 * @returns The history collapse element.
 */
export function ToolHistoryCollapse({
  history,
  t,
}: ToolHistoryCollapseProps): React.ReactElement {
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
                  <JsonPayload label={t('request')} value={record.requestArgs} />
                ) : null}
                {hasRes ? (
                  <JsonPayload
                    label={t('response')}
                    value={record.result}
                    style={hasReqArgs ? PAYLOAD_STACKED_STYLE : PAYLOAD_FIRST_STYLE}
                  />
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
        expandIcon={renderExpandIcon}
        items={historyItems}
      />
    </div>
  );
}
