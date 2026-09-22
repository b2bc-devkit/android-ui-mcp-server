/**
 * `HardwareControls` — the vertical hardware-button strip on the right edge
 * of the Live Preview tool window (Back, Home, Recents, Power, Volume,
 * Screenshot, Rotate, Screen on/off), mirroring the Android Studio
 * "Running Devices" side toolbar.
 */

import {
  ArrowLeftOutlined,
  CameraOutlined,
  CaretDownOutlined,
  CaretUpOutlined,
  DesktopOutlined,
  HomeOutlined,
  MobileOutlined,
  PoweroffOutlined,
  ReloadOutlined,
  UnorderedListOutlined,
} from '@ant-design/icons';
import type React from 'react';
import type { LivePreviewActions } from '../hooks/useLivePreview.js';
import { IconButton } from './ui/index.js';

/**
 * Props for the {@link HardwareControls} component.
 */
export interface HardwareControlsProps {
  /** Translation function for the active locale. */
  t: (key: string) => string;
  /** Hardware-button actions bound to the active device serial. */
  actions: LivePreviewActions;
  /** Whether all controls are disabled (no connected preview). */
  disabled: boolean;
}

/**
 * Renders the vertical hardware control strip.
 *
 * @param props - The {@link HardwareControlsProps} for the component.
 * @returns The control strip element.
 */
export function HardwareControls({
  t,
  actions,
  disabled,
}: HardwareControlsProps): React.ReactElement {
  const buttons: { key: string; title: string; icon: React.ReactNode; onClick: () => void }[] = [
    { key: 'back', title: t('livePreviewBtnBack'), icon: <ArrowLeftOutlined />, onClick: actions.back },
    { key: 'home', title: t('livePreviewBtnHome'), icon: <HomeOutlined />, onClick: actions.home },
    { key: 'recent', title: t('livePreviewBtnRecent'), icon: <UnorderedListOutlined />, onClick: actions.recent },
    { key: 'power', title: t('livePreviewBtnPower'), icon: <PoweroffOutlined />, onClick: actions.power },
    { key: 'vol-up', title: t('livePreviewBtnVolumeUp'), icon: <CaretUpOutlined />, onClick: actions.volumeUp },
    { key: 'vol-down', title: t('livePreviewBtnVolumeDown'), icon: <CaretDownOutlined />, onClick: actions.volumeDown },
    { key: 'screenshot', title: t('livePreviewBtnScreenshot'), icon: <CameraOutlined />, onClick: actions.screenshot },
    { key: 'rotate', title: t('livePreviewBtnRotate'), icon: <ReloadOutlined />, onClick: actions.rotate },
    { key: 'screen-on', title: t('livePreviewBtnScreenOn'), icon: <DesktopOutlined />, onClick: actions.screenOn },
    { key: 'screen-off', title: t('livePreviewBtnScreenOff'), icon: <MobileOutlined />, onClick: actions.screenOff },
  ];

  return (
    <div className="live-preview-controls">
      {buttons.map((btn) => (
        <IconButton
          key={btn.key}
          className="live-preview-ctrl-btn"
          icon={btn.icon}
          onClick={btn.onClick}
          title={btn.title}
          tooltipPlacement="left"
          disabled={disabled}
        />
      ))}
    </div>
  );
}
