/**
 * `ScrcpyPopover` — aggregate status of per-device scrcpy live-preview
 * sessions, shown next to the ADB and UiAutomator widgets in the "Connected
 * Devices" header, with a hover popover listing per-device state, video
 * resolution and server version.
 */
import { Popover, Tag, Typography } from 'antd';
import type React from 'react';
import { memo, useMemo } from 'react';
import type { ActiveSession } from '../types.js';
import { aggregateScrcpyTone, scrcpyDevices } from '../utils/scrcpy.js';
import { Codicon } from './ui/index.js';

/**
 * Props for the {@link ScrcpyPopover} component.
 */
export interface ScrcpyPopoverProps {
  /** Translation function for the active locale. */
  t: (key: string) => string;
  /** Active sessions carrying per-device scrcpy session status. */
  activeSessions: ActiveSession[];
}

/**
 * Renders the scrcpy live-preview widget + per-device popover.
 *
 * @param props - The {@link ScrcpyPopoverProps} for the component.
 * @returns The popover-wrapped widget element.
 */
export const ScrcpyPopover = memo(({
  t,
  activeSessions,
}: ScrcpyPopoverProps): React.ReactElement => {
  const devices = useMemo(() => scrcpyDevices(activeSessions), [activeSessions]);
  const tone = aggregateScrcpyTone(devices);
  const streaming = devices.filter((d) => d.status != null).length;

  const text =
    devices.length === 0
      ? `${t('scrcpy')}: —`
      : `${t('scrcpy')}: ${streaming}/${devices.length}`;

  return (
    <Popover
      trigger="hover"
      placement="bottomLeft"
      title={t('scrcpyDetails')}
      content={
        <div className="uia-details">
          {devices.length === 0 ? (
            <Typography.Text type="secondary">{t('uiAutomatorNoDevices')}</Typography.Text>
          ) : (
            <table className="details-table">
              <thead>
                <tr>
                  <th>{t('sessionDetailDevice')}</th>
                  <th>{t('sessionDetailState')}</th>
                  <th>{t('scrcpyResolution')}</th>
                  <th>{t('uiAutomatorVersion')}</th>
                </tr>
              </thead>
              <tbody>
                {devices.map((d) => (
                  <tr key={d.id} data-state={d.status ? 'streaming' : 'stopped'}>
                    <td>{d.label}</td>
                    <td>
                      <Tag color={d.status ? 'success' : 'default'}>
                        {d.status ? t('livePreviewConnected') : t('livePreviewDisconnected')}
                      </Tag>
                    </td>
                    <td className="details-table-dim">
                      {d.status ? `${d.status.width}x${d.status.height}` : '—'}
                    </td>
                    <td className="details-table-dim">{d.status?.version ?? '—'}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
        </div>
      }
    >
      <span className={`uia-status-widget ${tone}`} title={text}>
        <Codicon name="device-camera-video" className="adb-info-icon" />
        {text}
      </span>
    </Popover>
  );
});
