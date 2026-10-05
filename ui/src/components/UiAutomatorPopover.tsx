/**
 * `UiAutomatorPopover` — aggregate status of the persistent on-device
 * UiAutomator2 servers, shown next to the ADB widget in the "Connected
 * Devices" header, with a hover popover listing per-device state.
 */

import { RobotOutlined } from '@ant-design/icons';
import { Popover, Tag, Typography } from 'antd';
import type React from 'react';
import { memo, useMemo } from 'react';
import type { ActiveSession, UiAutomatorState } from '../types.js';
import {
  aggregateUiAutomatorTone,
  uiAutomatorDevices,
  uiAutomatorStateLabel,
} from '../utils/uiAutomator.js';

/**
 * Props for the {@link UiAutomatorPopover} component.
 */
export interface UiAutomatorPopoverProps {
  /** Translation function for the active locale. */
  t: (key: string) => string;
  /** Active sessions carrying per-device server status. */
  activeSessions: ActiveSession[];
}

const TAG_COLORS: Record<UiAutomatorState, string> = {
  stopped: 'default',
  installing: 'processing',
  starting: 'processing',
  running: 'success',
  error: 'error',
  disabled: 'default',
};

/**
 * Renders the UiAutomator server widget + per-device popover.
 *
 * @param props - The {@link UiAutomatorPopoverProps} for the component.
 * @returns The popover-wrapped widget element.
 */
export const UiAutomatorPopover = memo(({
  t,
  activeSessions,
}: UiAutomatorPopoverProps): React.ReactElement => {
  const devices = useMemo(() => uiAutomatorDevices(activeSessions), [activeSessions]);
  const tone = aggregateUiAutomatorTone(devices);
  const running = devices.filter((d) => d.status.state === 'running').length;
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
        devices.length === 0 ? (
          <Typography.Text type="secondary">{t('uiAutomatorNoDevices')}</Typography.Text>
        ) : (
          <div className="uia-details">
            {devices.map((d) => (
              <div key={d.id} className="uia-details-row" data-state={d.status.state}>
                <Typography.Text>{d.label}</Typography.Text>
                <Tag color={TAG_COLORS[d.status.state]}>
                  {uiAutomatorStateLabel(t, d.status.state)}
                </Tag>
                {d.status.version && (
                  <Typography.Text type="secondary">
                    {t('uiAutomatorVersion')}: {d.status.version}
                  </Typography.Text>
                )}
                {d.status.localPort != null && (
                  <Typography.Text type="secondary">
                    {t('adbPort')}: {d.status.localPort}
                  </Typography.Text>
                )}
                {d.status.message && (
                  <Typography.Text type="danger">{d.status.message}</Typography.Text>
                )}
              </div>
            ))}
          </div>
        )
      }
    >
      <span className={`uia-status-widget ${tone}`} title={text}>
        <RobotOutlined className="adb-info-icon" />
        {text}
      </span>
    </Popover>
  );
});
