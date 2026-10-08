/**
 * `DeviceTabBar` — the device tab strip at the top of the Live Preview
 * ("Running Devices") tool window, built on antd `Tabs`. One tab per
 * connected device; the active tab shows the accent ink bar. With no devices
 * a single static "Live Preview" tab is shown.
 */
import { Tabs, type TabsProps } from 'antd';
import type React from 'react';
import { useCallback, useMemo } from 'react';
import type { LivePreviewDevice } from '../utils/livePreviewDevices.js';
import { Codicon } from './ui/index.js';

const PLACEHOLDER_TAB_KEY = '__live-preview__';

/**
 * Props for the {@link DeviceTabBar} component.
 */
export interface DeviceTabBarProps {
  /** Translation function for the active locale. */
  t: (key: string) => string;
  /** Connected devices to show as tabs. */
  devices: LivePreviewDevice[];
  /** Currently selected device serial. */
  selectedSerial: string | null;
  /** Called when the user picks a different device tab. */
  onDeviceChange: (serial: string) => void;
}

/**
 * Renders the device tab strip.
 *
 * @param props - The {@link DeviceTabBarProps} for the component.
 * @returns The tab bar element.
 */
export function DeviceTabBar({
  t,
  devices,
  selectedSerial,
  onDeviceChange,
}: DeviceTabBarProps): React.ReactElement {
  const items = useMemo<NonNullable<TabsProps['items']>>(
    () =>
      devices.length === 0
        ? [{ key: PLACEHOLDER_TAB_KEY, label: t('livePreviewTitle') }]
        : devices.map((device) => ({
            key: device.serial,
            label: device.label,
            icon: <Codicon name="device-mobile" />,
          })),
    [devices, t],
  );

  const activeKey =
    devices.length === 0 ? PLACEHOLDER_TAB_KEY : (selectedSerial ?? devices[0]?.serial);

  const onChange = useCallback(
    (key: string) => {
      if (key !== PLACEHOLDER_TAB_KEY) onDeviceChange(key);
    },
    [onDeviceChange],
  );

  return (
    <Tabs
      className="live-preview-tabbar"
      size="small"
      tabBarGutter={0}
      items={items}
      activeKey={activeKey}
      onChange={onChange}
    />
  );
}
