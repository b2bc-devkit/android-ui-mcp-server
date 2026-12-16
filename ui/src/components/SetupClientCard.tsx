/**
 * `SetupClientCard` — one row in the Setup client list: a checkbox, the
 * client display name with a status tag (detected / not detected / already
 * added), the config path, and a success note when configured.
 */

import { Card, Tag, Typography } from 'antd';
import type React from 'react';
import { useCallback } from 'react';
import type { SetupClient } from '../hooks/useSetupClients.js';
import { Codicon } from './ui/index.js';

/**
 * Props for the {@link SetupClientCard} component.
 */
export interface SetupClientCardProps {
  /** The detected client to render. */
  client: SetupClient;
  /** Whether the client is selected for config writing. */
  checked: boolean;
  /** Toggle the selection state. */
  onToggle: (id: string) => void;
  /** Translation function for the active locale. */
  t: (key: string) => string;
}

/**
 * Renders one setup client card.
 *
 * @param props - The {@link SetupClientCardProps} for the component.
 * @returns The client card element.
 */
export function SetupClientCard({
  client,
  checked,
  onToggle,
  t,
}: SetupClientCardProps): React.ReactElement {
  const disabled = !client.installed;
  const onChange = useCallback(() => {
    onToggle(client.id);
  }, [onToggle, client.id]);
  const stopPropagation = useCallback((e: React.SyntheticEvent) => {
    e.stopPropagation();
  }, []);

  return (
    <Card
      className={`setup-client-card${checked ? ' is-selected' : ''}${
        disabled ? ' setup-client-disabled' : ''
      }`}
      size="small"
    >
      <div className="setup-client-row" title={client.configPath || undefined}>
        <input
          type="checkbox"
          className="setup-client-native"
          aria-label={client.displayName}
          checked={checked}
          disabled={disabled}
          onClick={stopPropagation}
          onChange={onChange}
        />
        <span className="setup-client-check" aria-hidden="true">
          <Codicon name="check" />
        </span>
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
