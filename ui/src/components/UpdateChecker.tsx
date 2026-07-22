/**
 * `UpdateChecker` — a small widget that checks GitHub Releases for a newer
 * version of the app via the `tauri-plugin-updater` backend commands
 * (`check_for_updates` / `install_update`).
 *
 * Renders a "Check for updates" button. When clicked:
 * - If no update is available, shows a success message.
 * - If an update is available, shows the version + release notes and a
 *   "Download & install" button that installs the update and restarts.
 *
 * The check is also triggered automatically once on mount (silent — only
 * shows a badge if an update is available).
 */

import { CheckCircleOutlined, DownloadOutlined, SyncOutlined } from '@ant-design/icons';
import { Alert, Space, Tag, Typography } from 'antd';
import type React from 'react';
import { useCallback, useEffect, useMemo, useState } from 'react';
import { nativeClient, type UpdateInfo } from '../nativeClient.js';
import { AppButton } from './AppButton.js';

const FULL_WIDTH_STYLE: React.CSSProperties = { width: '100%' };
const NO_MARGIN_BOTTOM_STYLE: React.CSSProperties = { marginBottom: 0 };

/**
 * Props for the {@link UpdateChecker} component.
 */
export interface UpdateCheckerProps {
  /** Current app version (from bootstrap). */
  currentVersion: string;
  /** Translation function for the active locale. */
  t: (key: string) => string;
}

type CheckState =
  | 'idle'
  | 'checking'
  | 'up-to-date'
  | 'available'
  | 'installing'
  | 'installed'
  | 'error';

/**
 * Renders the update checker widget.
 *
 * @param props - The {@link UpdateCheckerProps} for the component.
 * @returns The update checker JSX element.
 */
export function UpdateChecker({ currentVersion, t }: UpdateCheckerProps): React.ReactElement {
  const [state, setState] = useState<CheckState>('idle');
  const [update, setUpdate] = useState<UpdateInfo | null>(null);
  const [error, setError] = useState<string | null>(null);

  const check = useCallback(async () => {
    setState('checking');
    setError(null);
    try {
      const info = await nativeClient.checkForUpdates();
      setUpdate(info);
      setState(info.available ? 'available' : 'up-to-date');
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
      setState('error');
    }
  }, []);

  // Silent check on mount — only transitions to 'available' if an update exists.
  useEffect(() => {
    let cancelled = false;
    void (async () => {
      try {
        const info = await nativeClient.checkForUpdates();
        if (!cancelled && info.available) {
          setUpdate(info);
          setState('available');
        }
      } catch {
        // Silent failure on mount — user can manually retry.
      }
    })();
    return () => {
      cancelled = true;
    };
  }, []);

  const install = useCallback(async () => {
    setState('installing');
    setError(null);
    try {
      await nativeClient.installUpdate();
      setState('installed');
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
      setState('error');
    }
  }, []);

  const releaseNotesEllipsis = useMemo(
    () => ({ rows: 4, expandable: true, symbol: t('expand') }),
    [t],
  );

  return (
    <Space direction="vertical" size="small" style={FULL_WIDTH_STYLE}>
      <Space>
        <Typography.Text type="secondary">
          {t('currentVersion')}: {currentVersion}
        </Typography.Text>
        <AppButton
          icon={<SyncOutlined spin={state === 'checking'} />}
          size="small"
          onClick={check}
          disabled={state === 'checking' || state === 'installing'}
        >
          {t('checkForUpdates')}
        </AppButton>
      </Space>

      {state === 'available' && update && (
        <Alert
          type="info"
          showIcon
          icon={<Tag color="green">v{update.version}</Tag>}
          message={t('updateAvailable')}
          description={
            <Space direction="vertical" size="small">
              {update.body ? (
                <Typography.Paragraph
                  ellipsis={releaseNotesEllipsis}
                  style={NO_MARGIN_BOTTOM_STYLE}
                >
                  {update.body}
                </Typography.Paragraph>
              ) : null}
              <AppButton
                icon={<DownloadOutlined />}
                type="primary"
                size="small"
                onClick={install}
                loading={state === 'installing'}
              >
                {t('downloadAndInstall')}
              </AppButton>
            </Space>
          }
        />
      )}

      {state === 'up-to-date' && (
        <Alert type="success" showIcon icon={<CheckCircleOutlined />} message={t('upToDate')} />
      )}

      {state === 'installed' && (
        <Alert
          type="success"
          showIcon
          icon={<CheckCircleOutlined />}
          message={t('updateInstalled')}
        />
      )}

      {state === 'error' && error && (
        <Alert type="error" showIcon message={t('updateCheckFailed')} description={error} />
      )}
    </Space>
  );
}
