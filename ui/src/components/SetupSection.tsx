/**
 * Setup section component for the admin UI.
 *
 * Detects installed IDEs and AI agents, then lets the user add the packaged
 * Android UI MCP Server to the selected clients' MCP configs. Lives inside
 * the main dashboard.
 */

import { PlusCircleOutlined, ReloadOutlined, SettingOutlined } from '@ant-design/icons';
import { Card, Checkbox, Skeleton, Space, Tag, Typography } from 'antd';
import type React from 'react';
import { useCallback, useEffect, useRef, useState } from 'react';
import { nativeClient } from '../nativeClient.js';
import { AppButton } from './AppButton.js';
import { CollapsibleSection } from './CollapsibleSection.js';

const FULL_WIDTH_STYLE: React.CSSProperties = { width: '100%' };
const SKELETON_AVATAR = { size: 'small', shape: 'square' } as const;
const SKELETON_PARAGRAPH = { rows: 1, width: '60%' } as const;
const SKELETON_TITLE = { width: '40%' } as const;

interface SetupClientCardProps {
  client: SetupClient;
  checked: boolean;
  onToggle: (id: string) => void;
  t: (key: string) => string;
}

function SetupClientCard({
  client,
  checked,
  onToggle,
  t,
}: SetupClientCardProps): React.ReactElement {
  const disabled = !client.installed;
  const onChange = useCallback(() => {
    onToggle(client.id);
  }, [onToggle, client.id]);

  return (
    <Card
      key={client.id}
      className={`setup-client-card ${disabled ? 'setup-client-disabled' : ''}`}
      size="small"
    >
      <div className="setup-client-row">
        <Checkbox
          checked={checked}
          disabled={disabled}
          onChange={onChange}
        />
        <div className="setup-client-body">
          <div className="setup-client-name-line">
            <Typography.Text strong>{client.displayName}</Typography.Text>
            {client.alreadyConfigured ? (
              <Tag color="success">{t('setupAlreadyAdded') || 'already added'}</Tag>
            ) : disabled ? (
              <Tag>{t('setupNotDetected') || 'not detected'}</Tag>
            ) : (
              <Tag color="processing">{t('setupDetected') || 'detected'}</Tag>
            )}
          </div>
          <Typography.Text type="secondary" className="setup-client-path">
            {client.configPath || t('setupNoConfigPath') || 'No config file detected yet.'}
          </Typography.Text>
          {client.alreadyConfigured ? (
            <Typography.Text type="success" className="setup-client-status">
              {t('setupAlreadyConfigured') || 'Already configured.'}
            </Typography.Text>
          ) : null}
        </div>
      </div>
    </Card>
  );
}

interface SetupClient {
  id: string;
  displayName: string;
  kind: 'ide' | 'agent';
  installed: boolean;
  configPath: string | null;
  alreadyConfigured: boolean;
}

interface SetupResult {
  id: string;
  ok: boolean;
  created: boolean;
  configPath: string | null;
  error?: string;
}

/**
 * Props for the {@link SetupSection} component.
 */
export interface SetupSectionProps {
  /** Translation function for the active locale. */
  t: (key: string) => string;
  /** Whether the section body is currently collapsed. */
  collapsed: boolean;
  /** Callback invoked when the user clicks the collapse/expand toggle. */
  onToggleCollapse: () => void;
}

/**
 * Renders the "Setup Android MCP Server" section of the admin UI.
 *
 * @param props - The {@link SetupSectionProps} for the component.
 * @returns The setup section JSX element.
 */
export function SetupSection({
  t,
  collapsed,
  onToggleCollapse,
}: SetupSectionProps): React.ReactElement {
  const [clients, setClients] = useState<SetupClient[]>([]);
  const [selectedIds, setSelectedIds] = useState<Set<string>>(new Set());
  const [loading, setLoading] = useState(false);
  const [applying, setApplying] = useState(false);
  const [message, setMessage] = useState<string>('');
  const [messageTone, setMessageTone] = useState<'info' | 'warn' | 'error'>('info');
  const mountedRef = useRef(true);
  useEffect(() => {
    console.debug('[SetupSection] effect: mount');
    mountedRef.current = true;
    return () => {
      console.debug('[SetupSection] effect: unmount');
      mountedRef.current = false;
    };
  }, []);

  const fetchClients = useCallback(async () => {
    console.debug('[SetupSection] fetching clients via setup.detect');
    setLoading(true);
    setMessage('');
    try {
      const data = await nativeClient.command<SetupClient[]>('setup.detect', {});
      console.debug('[SetupSection] clients detected: ', data.length);
      if (mountedRef.current) {
        setClients(data);
        setSelectedIds(
          new Set(data.filter((c) => c.installed || c.alreadyConfigured).map((c) => c.id)),
        );
      }
    } catch (error: unknown) {
      console.error('[SetupSection] failed to detect clients: ', error);
      if (mountedRef.current) {
        const err = error as { message?: string };
        setMessage(t('setupDetectError') || `Detection failed: ${err.message ?? 'unknown'}`);
        setMessageTone('error');
      }
    } finally {
      if (mountedRef.current) setLoading(false);
    }
  }, [t]);

  useEffect(() => {
    console.debug('[SetupSection] effect: collapsed state changed', { collapsed });
    if (!collapsed) {
      void fetchClients();
    }
  }, [collapsed, fetchClients]);

  const toggleClient = useCallback((id: string) => {
    console.debug('[SetupSection] action: toggle client selection: ', id);
    setSelectedIds((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  }, []);

  const handleApply = useCallback(async () => {
    if (selectedIds.size === 0) {
      console.warn('[SetupSection] apply attempted with no clients selected');
      setMessage(t('setupSelectAtLeastOne') || 'Select at least one client.');
      setMessageTone('warn');
      return;
    }
    console.debug('[SetupSection] applying config to clients: ', Array.from(selectedIds));
    setApplying(true);
    setMessage('');
    try {
      const results = await nativeClient.command<SetupResult[]>('setup.apply', {
        ids: Array.from(selectedIds),
      });
      console.debug('[SetupSection] config apply results: ', results);
      const failed = results.filter((r) => !r.ok);
      const added = results.filter((r) => r.ok && r.created);
      const updated = results.filter((r) => r.ok && !r.created);
      if (mountedRef.current) {
        if (failed.length > 0) {
          setMessage(
            `${t('setupApplyFailed') || 'Failed for'} ${failed.map((r) => r.id).join(', ')}.`,
          );
          setMessageTone('error');
        } else if (added.length > 0 || updated.length > 0) {
          setMessage(
            [
              added.length > 0 ? `${t('setupAdded') || 'Added'} ${added.length}.` : '',
              updated.length > 0 ? `${t('setupUpdated') || 'Updated'} ${updated.length}.` : '',
            ]
              .filter(Boolean)
              .join(' ') ||
              t('setupApplySuccess') ||
              'Configuration applied.',
          );
          setMessageTone('info');
        } else {
          setMessage(t('setupApplySuccess') || 'Configuration applied.');
          setMessageTone('info');
        }
        await fetchClients();
      }
    } catch (error: unknown) {
      console.error('[SetupSection] failed to apply config: ', error);
      if (mountedRef.current) {
        const err = error as { message?: string };
        setMessage(`${t('setupApplyError') || 'Apply failed'}: ${err.message ?? 'unknown'}`);
        setMessageTone('error');
      }
    } finally {
      if (mountedRef.current) setApplying(false);
    }
  }, [selectedIds, t, fetchClients]);

  const groupLabel = (kind: 'ide' | 'agent') =>
    kind === 'agent' ? t('setupAiAgents') || 'AI Agents' : t('setupIdes') || 'IDEs';

  const grouped = clients.reduce(
    (acc, client) => {
      acc[client.kind].push(client);
      return acc;
    },
    { ide: [] as SetupClient[], agent: [] as SetupClient[] },
  );

  const renderClient = (client: SetupClient) => (
    <SetupClientCard
      key={client.id}
      client={client}
      checked={selectedIds.has(client.id)}
      onToggle={toggleClient}
      t={t}
    />
  );

  return (
    <CollapsibleSection
      className="stacked-section setup-section"
      title={
        <Space>
          <SettingOutlined className="section-title-icon section-title-icon-setup" />
          {t('setupTitle') || 'Setup Android MCP Server'}
        </Space>
      }
      collapsed={collapsed}
      onToggle={onToggleCollapse}
      t={t}
    >
      <Typography.Paragraph className="setup-description">
        {t('setupDescription') ||
          'Detect your installed IDEs and AI agents, then add this MCP server to the ones you choose.'}
      </Typography.Paragraph>

      {loading && clients.length === 0 && (
        <Space direction="vertical" size={12} style={FULL_WIDTH_STYLE} className="setup-loading">
          {[0, 1, 2, 3].map((i) => (
            <Card key={i} size="small" className="setup-client-card">
              <Skeleton
                active
                avatar={SKELETON_AVATAR}
                paragraph={SKELETON_PARAGRAPH}
                title={SKELETON_TITLE}
              />
            </Card>
          ))}
        </Space>
      )}

      {!loading && clients.length === 0 && !message && (
        <Typography.Text type="secondary">
          {t('setupNoClients') || 'No clients detected.'}
        </Typography.Text>
      )}

      {(['ide', 'agent'] as const).map((kind) => {
        const items = grouped[kind];
        if (items.length === 0) return null;
        return (
          <div key={kind} className="setup-group">
            <Typography.Text className="setup-group-title" type="secondary">
              {groupLabel(kind)}
            </Typography.Text>
            {items.map(renderClient)}
          </div>
        );
      })}

      {message ? (
        <Typography.Paragraph className={`setup-message setup-message-${messageTone}`}>
          {message}
        </Typography.Paragraph>
      ) : null}

      <div className="setup-actions">
        <AppButton
          type="primary"
          icon={<PlusCircleOutlined />}
          loading={applying}
          disabled={loading || clients.length === 0}
          onClick={handleApply}
        >
          {t('setupAddToSelected') || 'Add to selected'}
        </AppButton>
        <AppButton
          icon={<ReloadOutlined />}
          onClick={fetchClients}
          loading={loading}
          disabled={loading}
        >
          {t('setupRefresh') || 'Refresh'}
        </AppButton>
      </div>
    </CollapsibleSection>
  );
}
