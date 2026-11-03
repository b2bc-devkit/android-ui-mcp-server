/**
 * `UiAutomatorPopover` — aggregate status of the persistent on-device
 * UiAutomator2 servers, shown next to the ADB widget in the "Connected
 * Devices" header, with a hover popover listing per-device state plus the
 * runtime enable/disable switch and per-device restart button.
 */
import { Button, Popover, Switch, Tag, Typography } from 'antd';
import type React from 'react';
import { memo, useCallback, useMemo, useState } from 'react';
import { nativeClient } from '../nativeClient.js';
import type { ActiveSession, UiAutomatorState } from '../types.js';
import { debugLog } from '../utils/debugLog.js';
import {
  aggregateUiAutomatorTone,
  uiAutomatorDevices,
  uiAutomatorStateLabel,
  type UiAutomatorDevice,
} from '../utils/uiAutomator.js';
import { Codicon } from './ui/index.js';

/**
 * Props for the {@link UiAutomatorPopover} component.
 */
export interface UiAutomatorPopoverProps {
  /** Translation function for the active locale. */
  t: (key: string) => string;
  /** Active sessions carrying per-device server status. */
  activeSessions: ActiveSession[];
  /** Whether the persistent server feature is enabled (runtime toggle). */
  uiAutomatorEnabled: boolean;
}

const TAG_COLORS: Record<UiAutomatorState, string> = {
  stopped: 'default',
  installing: 'processing',
  starting: 'processing',
  running: 'success',
  error: 'error',
  disabled: 'default',
};

interface DeviceRowProps {
  t: (key: string) => string;
  device: UiAutomatorDevice;
  enabled: boolean;
  busy: string | null;
  onRestart: (deviceId: string, serial: string) => void;
}

/** One per-device status row inside the popover. */
const DeviceRow = memo(
  ({ t, device: d, enabled, busy, onRestart }: DeviceRowProps): React.ReactElement => {
    const handleRestart = useCallback(() => {
      void onRestart(d.id, d.serial ?? d.id);
    }, [d.id, d.serial, onRestart]);
    return (
      <>
        <tr data-state={d.status.state}>
          <td>{d.label}</td>
          <td>
            <Tag color={TAG_COLORS[d.status.state]}>
              {uiAutomatorStateLabel(t, d.status.state)}
            </Tag>
          </td>
          <td className="details-table-dim">{d.status.version ?? '—'}</td>
          <td className="details-table-dim">{d.status.localPort ?? '—'}</td>
          <td className="details-table-action">
            {enabled && d.serial && (
              <Button
                size="small"
                icon={<Codicon name="refresh" />}
                disabled={
                  busy !== null ||
                  d.status.state === 'installing' ||
                  d.status.state === 'starting'
                }
                loading={busy === `restart:${d.id}`}
                onClick={handleRestart}
              >
                {t('uiAutomatorRestart')}
              </Button>
            )}
          </td>
        </tr>
        {d.status.message && (
          <tr>
            <td colSpan={5} className="details-table-message">
              {d.status.message}
            </td>
          </tr>
        )}
      </>
    );
  },
);

/**
 * Renders the UiAutomator server widget + per-device popover.
 *
 * @param props - The {@link UiAutomatorPopoverProps} for the component.
 * @returns The popover-wrapped widget element.
 */
export const UiAutomatorPopover = memo(({
  t,
  activeSessions,
  uiAutomatorEnabled,
}: UiAutomatorPopoverProps): React.ReactElement => {
  const devices = useMemo(() => uiAutomatorDevices(activeSessions), [activeSessions]);
  const tone = aggregateUiAutomatorTone(devices);
  const running = devices.filter((d) => d.status.state === 'running').length;
  // In-flight ui_command: 'toggle' for the switch, `restart:<id>` per device.
  const [busy, setBusy] = useState<string | null>(null);

  const setEnabled = useCallback(async (enabled: boolean): Promise<void> => {
    setBusy('toggle');
    try {
      await nativeClient.command('uiautomator.setEnabled', { enabled });
    } catch (error) {
      debugLog(`[UiAutomatorPopover] setEnabled failed: ${String(error)}`);
    } finally {
      setBusy(null);
    }
  }, []);

  const restart = useCallback(async (deviceId: string, serial: string): Promise<void> => {
    const key = `restart:${deviceId}`;
    setBusy(key);
    try {
      await nativeClient.command('uiautomator.restart', { serial });
    } catch (error) {
      debugLog(`[UiAutomatorPopover] restart failed: ${String(error)}`);
    } finally {
      setBusy(null);
    }
  }, []);

  const handleToggle = useCallback(
    (checked: boolean) => {
      void setEnabled(checked);
    },
    [setEnabled],
  );

  const text =
    devices.length === 0
      ? `${t('uiAutomator')}: —`
      : `${t('uiAutomator')}: ${running}/${devices.length}`;

  return (
    <Popover
      trigger="hover"
      placement="bottomLeft"
      title={t('uiAutomatorDetails')}
      content={
        <div className="uia-details">
          <div className="uia-details-row uia-controls">
            <Typography.Text>{t('uiAutomatorEnabled')}</Typography.Text>
            <Switch
              size="small"
              checked={uiAutomatorEnabled}
              loading={busy === 'toggle'}
              onChange={handleToggle}
            />
          </div>
          {devices.length === 0 ? (
            <Typography.Text type="secondary">{t('uiAutomatorNoDevices')}</Typography.Text>
          ) : (
            <table className="details-table">
              <thead>
                <tr>
                  <th>{t('sessionDetailDevice')}</th>
                  <th>{t('sessionDetailState')}</th>
                  <th>{t('uiAutomatorVersion')}</th>
                  <th>{t('adbPort')}</th>
                  <th>{t('uiAutomatorRestart')}</th>
                </tr>
              </thead>
              <tbody>
                {devices.map((d) => (
                  <DeviceRow
                    key={d.id}
                    t={t}
                    device={d}
                    enabled={uiAutomatorEnabled}
                    busy={busy}
                    onRestart={restart}
                  />
                ))}
              </tbody>
            </table>
          )}
        </div>
      }
    >
      <span className={`uia-status-widget ${tone}`} title={text}>
        <Codicon name="robot" className="adb-info-icon" />
        {text}
      </span>
    </Popover>
  );
});
