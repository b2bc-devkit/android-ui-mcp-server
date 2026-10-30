/**
 * `HardwareControls` — the labeled hardware-button strip below the Live
 * Preview viewport (Back, Home, Recents, Power, Volume, Screenshot, Rotate,
 * Screen on/off), mirroring the Android Studio "Running Devices" toolbar.
 */
import { Spin } from 'antd';
import type React from 'react';
import type { LivePreviewActions } from '../hooks/useLivePreview.js';
import { Codicon } from './ui/index.js';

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
  /** Key of the action currently in flight — the matching button shows a
   *  spinner and the whole strip is disabled while it runs. */
  busyKey?: string | null;
}

/**
 * Renders the horizontal hardware control strip with icon-over-label buttons.
 *
 * @param props - The {@link HardwareControlsProps} for the component.
 * @returns The control strip element.
 */
export function HardwareControls({
  t,
  actions,
  disabled,
  busyKey,
}: HardwareControlsProps): React.ReactElement {
  const buttons: { key: string; title: string; icon: React.ReactNode; onClick: () => void }[] = [
    { key: 'back', title: t('livePreviewBtnBack'), icon: <Codicon name="arrow-left" />, onClick: actions.back },
    { key: 'home', title: t('livePreviewBtnHome'), icon: <Codicon name="home" />, onClick: actions.home },
    { key: 'recent', title: t('livePreviewBtnRecent'), icon: <Codicon name="list-unordered" />, onClick: actions.recent },
    { key: 'power', title: t('livePreviewBtnPower'), icon: <Codicon name="stop-circle" />, onClick: actions.power },
    { key: 'vol-up', title: t('livePreviewBtnVolumeUp'), icon: <Codicon name="chevron-up" />, onClick: actions.volumeUp },
    { key: 'vol-down', title: t('livePreviewBtnVolumeDown'), icon: <Codicon name="chevron-down" />, onClick: actions.volumeDown },
    { key: 'screenshot', title: t('livePreviewBtnScreenshot'), icon: <Codicon name="device-camera" />, onClick: actions.screenshot },
    { key: 'rotate', title: t('livePreviewBtnRotate'), icon: <Codicon name="refresh" />, onClick: actions.rotate },
    { key: 'screen-on', title: t('livePreviewBtnScreenOn'), icon: <Codicon name="device-desktop" />, onClick: actions.screenOn },
    { key: 'screen-off', title: t('livePreviewBtnScreenOff'), icon: <Codicon name="device-mobile" />, onClick: actions.screenOff },
  ];

  return (
    <div className="live-preview-controls">
      {buttons.map((btn) => (
        <button
          key={btn.key}
          type="button"
          className="live-preview-ctrl-btn"
          onClick={btn.onClick}
          disabled={disabled || busyKey != null}
          title={btn.title}
          aria-label={btn.title}
        >
          {busyKey === btn.key ? <Spin size="small" /> : btn.icon}
          <span className="live-preview-ctrl-label">{btn.title}</span>
        </button>
      ))}
    </div>
  );
}
