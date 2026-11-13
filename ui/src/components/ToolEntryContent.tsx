/**
 * `ToolEntryContent` — the expanded body of one MCP tool entry: its Markdown
 * documentation (lazy-loaded), the last call's request/response payload
 * (rendering screenshots inline when detected), and the full invocation
 * history via {@link ToolHistoryCollapse}.
 */

import { Skeleton, Typography } from 'antd';
import type React from 'react';
import { lazy, Suspense } from 'react';
import type { ActiveTool } from '../types.js';
import { formatJson } from '../utils/formatHelpers.js';
import { ToolHistoryCollapse } from './ToolHistoryCollapse.js';
import { JsonPayload, ScrollArea } from './ui/index.js';

// react-markdown + remark-gfm are heavy — lazy-load the renderer so it stays
// out of the initial bundle.
const MarkdownRenderer = lazy(() =>
  import('./MarkdownRenderer.js').then((m) => ({ default: m.MarkdownRenderer })),
);

const LAST_CALL_LABEL_STYLE: React.CSSProperties = {
  fontSize: 12,
  textTransform: 'uppercase',
  letterSpacing: 1,
};
const JSON_PRE_STYLE: React.CSSProperties = {
  marginTop: 4,
  padding: 8,
  background: 'var(--md-code-bg)',
  borderRadius: 4,
  fontSize: 12,
  whiteSpace: 'pre-wrap',
  wordBreak: 'break-all',
};
const SCREENSHOT_STYLE: React.CSSProperties = { maxWidth: '100%', borderRadius: 4 };
const SKELETON_PARAGRAPH_4: { rows: number } = { rows: 4 };
const LAST_CALL_WRAP_STYLE: React.CSSProperties = { marginTop: 8 };
const RESPONSE_WRAP_STYLE: React.CSSProperties = { marginTop: 8 };
const RESPONSE_WRAP_FIRST_STYLE: React.CSSProperties = { marginTop: 4 };
const SCREENSHOT_WRAP_STYLE: React.CSSProperties = { marginTop: 4 };

const EMPTY_HISTORY: NonNullable<ActiveTool['invocationHistory']> = [];

/**
 * Props for the {@link ToolEntryContent} component.
 */
export interface ToolEntryContentProps {
  /** The tool to render details for. */
  tool: ActiveTool;
  /** Translation function for the active locale. */
  t: (key: string) => string;
  /** Cached Markdown doc for the tool (`undefined` = still loading, `null` = none). */
  toolMd: string | null | undefined;
}

/**
 * Renders the expanded content of a tool entry.
 *
 * @param props - The {@link ToolEntryContentProps} for the component.
 * @returns The entry content element.
 */
export function ToolEntryContent({
  tool,
  t,
  toolMd,
}: ToolEntryContentProps): React.ReactElement {
  const hasResult = !!tool.lastResult && Object.keys(tool.lastResult).length > 0;
  const hasLastRequestArgs =
    !!tool.lastRequestArgs && Object.keys(tool.lastRequestArgs).length > 0;
  const hasHistory =
    Array.isArray(tool.invocationHistory) && tool.invocationHistory.length > 0;

  const result = tool.lastResult as Record<string, unknown> | undefined;
  // Detect screenshot result: has a top-level or nested base64 string.
  const nestedResult = result?.result as Record<string, unknown> | undefined;
  const base64 =
    typeof result?.base64 === 'string'
      ? result.base64
      : typeof nestedResult?.base64 === 'string'
        ? (nestedResult.base64 as string)
        : null;

  return (
    <div>
      {toolMd === undefined ? (
        <Skeleton active paragraph={SKELETON_PARAGRAPH_4} />
      ) : toolMd ? (
        <div className="tool-md-description">
          <Suspense fallback={<Skeleton active paragraph={SKELETON_PARAGRAPH_4} />}>
            <MarkdownRenderer>{toolMd}</MarkdownRenderer>
          </Suspense>
        </div>
      ) : null}

      {hasLastRequestArgs || hasResult ? (
        <div style={LAST_CALL_WRAP_STYLE}>
          <Typography.Text type="secondary" style={LAST_CALL_LABEL_STYLE}>
            {t('lastCall')}
          </Typography.Text>
          {hasLastRequestArgs ? (
            <JsonPayload label={t('request')} value={tool.lastRequestArgs} />
          ) : null}
          {hasResult ? (
            <div style={hasLastRequestArgs ? RESPONSE_WRAP_STYLE : RESPONSE_WRAP_FIRST_STYLE}>
              <Typography.Text type="secondary" style={LAST_CALL_LABEL_STYLE}>
                {t('response')}
              </Typography.Text>
              {base64 ? (
                <div style={SCREENSHOT_WRAP_STYLE}>
                  <img
                    src={`data:image/png;base64,${base64}`}
                    alt={t('screenshotAlt')}
                    style={SCREENSHOT_STYLE}
                  />
                </div>
              ) : (
                <ScrollArea>
                  <pre style={JSON_PRE_STYLE}>{formatJson(result)}</pre>
                </ScrollArea>
              )}
            </div>
          ) : null}
        </div>
      ) : null}

      {hasHistory ? (
        <ToolHistoryCollapse history={tool.invocationHistory ?? EMPTY_HISTORY} t={t} />
      ) : null}
    </div>
  );
}
