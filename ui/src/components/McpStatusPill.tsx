/**
 * `McpStatusPill` — the compact MCP server status pill in the unified
 * header: a quiet tinted chip with a live status dot. Clicking opens a
 * popover with the listener endpoint and the server lifecycle actions
 * (copy endpoint URL, restart the MCP listener, stop the server).
 */
import { Popover, Typography } from 'antd';
import type React from 'react';
import { memo, useCallback, useState } from 'react';
import { nativeClient } from '../nativeClient.js';
import type { ChannelState } from '../types.js';
import { copyTextToClipboard } from '../utils/clipboard.js';
import { AppButton, Codicon } from './ui/index.js';

/** Props for the {@link McpStatusPill} component. */
export interface McpStatusPillProps {
  /** Translation function for the active locale. */
  t: (key: string) => string;
  /** Native IPC channel state — the pill is green while the host serves it. */
  channelState: ChannelState;
  /** Quit the app (the former "Stop MCP Server" header action). */
  onShutdownServer: () => void;
  /** Success toast for the copy/restart feedback. */
  showSuccess: (title: string) => void;
  /** Error toast for failed control commands. */
  showError: (title: string, details?: string | Error | unknown) => void;
}

interface McpEndpointResponse {
  success?: boolean;
  endpoint?: string;
}

/**
 * Renders the MCP server status pill + lifecycle popover.
 *
 * @param props - The {@link McpStatusPillProps} for the component.
 * @returns The pill element.
 */
export const McpStatusPill = memo(({
  t,
  channelState,
  onShutdownServer,
  showSuccess,
  showError,
}: McpStatusPillProps): React.ReactElement => {
  const [open, setOpen] = useState(false);
  const [busy, setBusy] = useState<string | null>(null);
  const [endpoint, setEndpoint] = useState<string | null>(null);
  const running = channelState === 'connected';

  const fetchEndpoint = useCallback(async (): Promise<string | null> => {
    try {
      const data = await nativeClient.command<McpEndpointResponse>('mcp.endpoint');
      return typeof data?.endpoint === 'string' ? data.endpoint : null;
    } catch {
      return null;
    }
  }, []);

  const handleOpenChange = useCallback(
    (next: boolean) => {
      setOpen(next);
      if (next) {
        void fetchEndpoint().then((value) => setEndpoint(value));
      }
    },
    [fetchEndpoint],
  );

  const handleCopyEndpoint = useCallback(() => {
    void (async () => {
      setBusy('copy');
      try {
        const value = endpoint ?? (await fetchEndpoint());
        if (!value) throw new Error('endpoint unavailable');
        setEndpoint(value);
        await copyTextToClipboard(`http://${value}`);
        showSuccess(t('mcpEndpointCopied'));
      } catch (error) {
        showError(String(error), error);
      } finally {
        setBusy(null);
      }
    })();
  }, [endpoint, fetchEndpoint, showSuccess, showError, t]);

  const handleRestart = useCallback(() => {
    void (async () => {
      setBusy('restart');
      try {
        await nativeClient.command('control.mcp.restart');
        showSuccess(t('mcpRestartRequested'));
      } catch (error) {
        showError(String(error), error);
      } finally {
        setBusy(null);
      }
    })();
  }, [showSuccess, showError, t]);

  return (
    <Popover
      trigger="click"
      placement="bottomRight"
      open={open}
      onOpenChange={handleOpenChange}
      title={t('mcpServer')}
      content={
        <div className="mcp-popover">
          <div className="mcp-popover-endpoint">
            <Typography.Text type="secondary">{t('mcpEndpoint')}</Typography.Text>
            <Typography.Text code className="mcp-popover-endpoint-value">
              {endpoint ?? '—'}
            </Typography.Text>
          </div>
          <div className="mcp-popover-actions">
            <AppButton
              size="small"
              icon={<Codicon name="copy" />}
              loading={busy === 'copy'}
              disabled={busy !== null}
              onClick={handleCopyEndpoint}
              testId="mcp-copy-endpoint"
            >
              {t('mcpCopyEndpoint')}
            </AppButton>
            <AppButton
              size="small"
              icon={<Codicon name="debug-restart" />}
              loading={busy === 'restart'}
              disabled={busy !== null}
              onClick={handleRestart}
              testId="mcp-restart-server"
            >
              {t('mcpRestartServer')}
            </AppButton>
            <AppButton
              size="small"
              danger
              icon={<Codicon name="debug-stop" />}
              disabled={busy !== null}
              onClick={onShutdownServer}
              testId="stop-mcp-server"
            >
              {t('stopMcpServer')}
            </AppButton>
          </div>
        </div>
      }
    >
      <button
        type="button"
        className={`mcp-status-pill ${running ? 'running' : 'stopped'}`}
        data-testid="mcp-status-pill"
        aria-label={t('mcpServer')}
      >
        <span className="mcp-status-dot" />
        <span className="mcp-status-label">{running ? t('mcpRunning') : t('mcpStopped')}</span>
      </button>
    </Popover>
  );
});
