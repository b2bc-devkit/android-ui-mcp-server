/**
 * `ToolProgress` — the "Tool calls" history tool window.
 *
 * A scrollable list of {@link ToolProgressEntryItem} rows with an
 * auto-scroll toggle (same pattern as the Diagnostics console). The card
 * stays mounted when there are no entries — as a docked tool window its
 * tab must keep rendering or the panel would look empty.
 */
import { Divider, Space, Switch, Typography } from 'antd';
import type React from 'react';
import { memo, useCallback, useMemo } from 'react';
import type SimpleBarCore from 'simplebar-core';
import SimpleBar from 'simplebar-react';
import type { ToolProgressEntry } from '../types.js';
import { ToolProgressEntryItem } from './ToolProgressEntry.js';
import { Codicon, CollapsibleSection, EmptyText, SectionTitle } from './ui/index.js';
import { FULL_WIDTH_STYLE } from '../utils/styles.js';

const AUTO_SCROLL_BAR_STYLE: React.CSSProperties = {
  width: '100%',
  justifyContent: 'flex-end',
};
const DIVIDER_STYLE: React.CSSProperties = { margin: '6px 0' };
const SIMPLEBAR_MAX_HEIGHT_STYLE: React.CSSProperties = { maxHeight: '32vh' };

/**
 * Props for the {@link ToolProgress} component.
 */
export interface ToolProgressProps {
  /** Translation function keyed by UI string key. */
  t: (key: string) => string;
  /** Tool progress entries to render, or undefined when none exist. */
  toolProgress?: ToolProgressEntry[];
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

/**
 * Tool calls history section of the admin UI.
 *
 * @param props - The {@link ToolProgressProps} for the component.
 * @returns The tool calls history card element.
 */
export const ToolProgress = memo(({
  t,
  toolProgress,
  expandedCollapsedToolKeys,
  setExpandedCollapsedToolKeys,
  autoScrollEnabled,
  setAutoScrollEnabled,
  toolProgressSimpleBarRef,
  onToolProgressScroll,
  scrollToolProgressToBottom,
  collapsed,
  onToggleCollapse,
}: ToolProgressProps): React.ReactElement | null => {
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

  const hasEntries = !!toolProgress && toolProgress.length > 0;

  return (
    <CollapsibleSection
      className="stacked-section tool-calls-history-card"
      title={
        <SectionTitle icon={<Codicon name="history" />} iconTone="history">
          {t('toolCallsHistory')}
        </SectionTitle>
      }
      collapsed={collapsed}
      onToggle={onToggleCollapse}
      t={t}
    >
      {hasEntries ? (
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
              {(toolProgress ?? []).map((entry) => (
                <ToolProgressEntryItem
                  key={`${entry.invocationId}-${entry.toolName}`}
                  entry={entry}
                  t={t}
                  expandedCollapsedToolKeys={expandedCollapsedToolKeys}
                  setExpandedCollapsedToolKeys={setExpandedCollapsedToolKeys}
                />
              ))}
            </Space>
          </SimpleBar>
        </Space>
      ) : (
        <EmptyText>{t('noToolCalls')}</EmptyText>
      )}
    </CollapsibleSection>
  );
});
