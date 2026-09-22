/**
 * `DeviceTabBar` — the device tab strip at the top of the Live Preview
 * ("Running Devices") tool window. One tab per connected device; the active
 * tab shows the accent underline. With no devices a single static
 * "Live Preview" tab is shown.
 */

import { MobileOutlined } from '@ant-design/icons';
import type React from 'react';
import type { LivePreviewDevice } from '../utils/livePreviewDevices.js';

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
  return (
    <div className="live-preview-tabbar" role="tablist">
      {devices.length === 0 ? (
        <span className="live-preview-tab is-active">{t('livePreviewTitle')}</span>
      ) : (
        devices.map((device) => (
          <button
            key={device.serial}
            type="button"
            role="tab"
            aria-selected={selectedSerial === device.serial}
            className={`live-preview-tab${selectedSerial === device.serial ? ' is-active' : ''}`}
            onClick={() => onDeviceChange(device.serial)}
          >
            <MobileOutlined />
            {device.label}
          </button>
        ))
      )}
    </div>
  );
}
