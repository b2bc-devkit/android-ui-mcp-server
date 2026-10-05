/**
 * `ScrcpyPopover` — aggregate status of per-device scrcpy live-preview
 * sessions, shown next to the ADB and UiAutomator widgets in the "Connected
 * Devices" header, with a hover popover listing per-device state, video
 * resolution and server version.
 */

import { VideoCameraOutlined } from '@ant-design/icons';
import { Popover, Tag, Typography } from 'antd';
import type React from 'react';
import { memo, useMemo } from 'react';
import type { ActiveSession } from '../types.js';
import { aggregateScrcpyTone, scrcpyDevices } from '../utils/scrcpy.js';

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
            devices.map((d) => (
              <div
                key={d.id}
                className="uia-details-row"
                data-state={d.status ? 'streaming' : 'stopped'}
              >
                <Typography.Text>{d.label}</Typography.Text>
                <Tag color={d.status ? 'success' : 'default'}>
                  {d.status ? t('livePreviewConnected') : t('livePreviewDisconnected')}
                </Tag>
                {d.status && (
                  <Typography.Text type="secondary">
                    {t('scrcpyResolution')}: {d.status.width}x{d.status.height} •{' '}
                    {t('uiAutomatorVersion')}: {d.status.version}
                  </Typography.Text>
                )}
              </div>
            ))
          )}
        </div>
      }
    >
      <span className={`uia-status-widget ${tone}`} title={text}>
        <VideoCameraOutlined className="adb-info-icon" />
        {text}
      </span>
    </Popover>
  );
});
