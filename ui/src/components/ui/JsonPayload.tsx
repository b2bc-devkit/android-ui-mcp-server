/**
 * `JsonPayload` — a labeled, horizontally-scrollable JSON block used for
 * tool request/response payloads in the Tools list and Tool Progress
 * sections (replaces five near-identical inline copies).
 */

import { Typography } from 'antd';
import type React from 'react';
import { formatJson } from '../../utils/formatHelpers.js';
import { ScrollArea } from './ScrollArea.js';

const LABEL_STYLE: React.CSSProperties = {
  fontSize: 11,
  textTransform: 'uppercase',
  letterSpacing: 1,
};
const PRE_STYLE: React.CSSProperties = {
  margin: '4px 0 0',
  padding: 8,
  background: 'rgba(0,0,0,0.25)',
  borderRadius: 4,
  fontSize: 11,
  whiteSpace: 'pre-wrap',
  wordBreak: 'break-all',
};

/**
 * Props for the {@link JsonPayload} component.
 */
export interface JsonPayloadProps {
  /** Small uppercase label above the payload (e.g. "Request"). */
  label: string;
  /** Value rendered as pretty-printed JSON. */
  value: unknown;
  /** Optional style applied to the wrapper div (e.g. marginTop). */
  style?: React.CSSProperties;
}

/**
 * Renders a labeled JSON payload block.
 *
 * @param props - The {@link JsonPayloadProps} for the component.
 * @returns The payload element.
 */
export function JsonPayload({ label, value, style }: JsonPayloadProps): React.ReactElement {
  return (
    <div style={style}>
      <Typography.Text type="secondary" style={LABEL_STYLE}>
        {label}
      </Typography.Text>
      <ScrollArea>
        <pre style={PRE_STYLE}>{formatJson(value)}</pre>
      </ScrollArea>
    </div>
  );
}
