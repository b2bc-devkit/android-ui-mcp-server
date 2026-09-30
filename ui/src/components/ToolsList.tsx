/**
 * `ToolsList` — the MCP tools tree ("Services"-style tool window).
 *
 * Renders a collapsible list of all known MCP tools. Each row shows the tool
 * name plus status tags; expanding a row reveals
 * {@link ToolEntryContent} (Markdown doc, last call payload, call history).
 */

import { CaretRightOutlined, ToolOutlined } from '@ant-design/icons';
import { Collapse, Skeleton, Space, Tag, Typography } from 'antd';
import type React from 'react';
import { memo, useCallback, useMemo } from 'react';
import type { ActiveTool } from '../types.js';
import { ToolEntryContent } from './ToolEntryContent.js';
import { CollapsibleSection, SectionTitle } from './ui/index.js';
import { FULL_WIDTH_STYLE } from '../utils/styles.js';

const MAIN_EXPAND_ICON_STYLE: React.CSSProperties = { fontSize: 12 };
const EMPTY_TOOLS_STYLE: React.CSSProperties = { width: '100%', padding: '12px 0' };
const TOOL_LABEL_STYLE: React.CSSProperties = {
  display: 'flex',
  alignItems: 'center',
  justifyContent: 'space-between',
  width: '100%',
};
const TOOL_LABEL_TAGS_STYLE: React.CSSProperties = {
  display: 'flex',
  alignItems: 'center',
  gap: 6,
  marginRight: 10,
};
const SKELETON_AVATAR_SQUARE: { size: 'small'; shape: 'square' } = {
  size: 'small',
  shape: 'square',
};
const SKELETON_TITLE_50: { width: string } = { width: '50%' };

/** Expand icon for the main tools Collapse (fontSize 12). */
function renderMainExpandIcon({ isActive }: { isActive?: boolean }) {
  return <CaretRightOutlined rotate={isActive ? 90 : 0} style={MAIN_EXPAND_ICON_STYLE} />;
}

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
 * @param props - The {@link ToolsListProps} for the component.
 * @returns The tools card element.
 */
export const ToolsList = memo(({
  t,
  activeTools,
  expandedToolKeys,
  setExpandedToolKeys,
  toolMdCache,
  collapsed,
  onToggleCollapse,
}: ToolsListProps): React.ReactElement => {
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
      activeTools.map((tool) => ({
        key: tool.name,
        label: (
          <div style={TOOL_LABEL_STYLE}>
            <Typography.Text code>{tool.name}</Typography.Text>
            <div style={TOOL_LABEL_TAGS_STYLE}>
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
          <ToolEntryContent tool={tool} t={t} toolMd={toolMdCache[tool.name]} />
        ),
      })),
    [activeTools, toolMdCache, t],
  );

  return (
    <CollapsibleSection
      className="stacked-section"
      title={
        <SectionTitle icon={<ToolOutlined />} iconTone="tools">
          {t('tools')}
        </SectionTitle>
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
});
