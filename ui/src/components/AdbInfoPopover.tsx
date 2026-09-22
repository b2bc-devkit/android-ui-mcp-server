/**
 * `AdbInfoPopover` — the ADB version widget shown in the "Connected Devices"
 * tool-window header, with a hover popover listing the detected `adb` binary
 * details (version, path, pid, host, port).
 */

import { InfoCircleOutlined } from '@ant-design/icons';
import { Descriptions, Popover, Typography } from 'antd';
import type React from 'react';
import { useMemo } from 'react';
import type { AdbRuntime } from '../types.js';

/**
 * Props for the {@link AdbInfoPopover} component.
 */
export interface AdbInfoPopoverProps {
  /** Translation function for the active locale. */
  t: (key: string) => string;
  /** ADB runtime info (installed status, version, message). */
  adbRuntime: AdbRuntime | null;
  /** Title (tooltip) text for the widget. */
  widgetTitle: string;
  /** Visible text for the widget. */
  widgetText: string;
}

/**
 * Renders the ADB version widget + details popover.
 *
 * @param props - The {@link AdbInfoPopoverProps} for the component.
 * @returns The popover-wrapped widget element.
 */
export function AdbInfoPopover({
  t,
  adbRuntime,
  widgetTitle,
  widgetText,
}: AdbInfoPopoverProps): React.ReactElement {
  const detailsItems = useMemo(
    () =>
      adbRuntime
        ? [
            { key: 'version', label: t('adbVersion'), children: adbRuntime.version || '—' },
            { key: 'path', label: t('adbPath'), children: adbRuntime.path || '—' },
            {
              key: 'pid',
              label: t('adbPid'),
              children: adbRuntime.pid != null ? String(adbRuntime.pid) : '—',
            },
            { key: 'host', label: t('adbHost'), children: adbRuntime.host || '—' },
            {
              key: 'port',
              label: t('adbPort'),
              children: adbRuntime.port != null ? String(adbRuntime.port) : '—',
            },
          ]
        : [],
    [t, adbRuntime],
  );

  return (
    <Popover
      trigger="hover"
      placement="bottomLeft"
      title={t('adbDetails')}
      content={
        adbRuntime?.installed ? (
          <Descriptions
            size="small"
            column={1}
            className="adb-details-descriptions"
            items={detailsItems}
          />
        ) : (
          <Typography.Text type="secondary">
            {adbRuntime?.message || t('adbMissing')}
          </Typography.Text>
        )
      }
    >
      <span
        className={`adb-version-widget ${adbRuntime?.installed ? 'ok' : 'missing'}`}
        title={widgetTitle}
      >
        {widgetText}
        <InfoCircleOutlined className="adb-info-icon" />
      </span>
    </Popover>
  );
}
