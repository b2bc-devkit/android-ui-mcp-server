/**
 * `HardwareControls` — the floating dock overlaid at the bottom center of
 * the Live Preview stage: icon-only buttons with tooltips in three logical
 * groups (navigation / hardware / actions) separated by hairline dividers.
 * Rare actions (screen on/off, stream start/stop) live in the trailing
 * overflow menu instead of a second row of labeled buttons.
 */
import { Dropdown, Tooltip, type MenuProps } from 'antd';
import type React from 'react';
import { useMemo } from 'react';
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
   *  spinner and the whole dock is disabled while it runs. */
  busyKey?: string | null;
  /** Whether the stream is currently live — controls the overflow menu's
   *  start/stop item. Omitted in the no-device empty state. */
  streaming?: boolean;
  /** Start the stream (overflow menu item). */
  onStartPreview?: () => void;
  /** Stop the stream (overflow menu item). */
  onStopPreview?: () => void;
}

interface DockButton {
  key: string;
  title: string;
  icon: React.ReactNode;
  onClick: () => void;
}

const MENU_TRIGGER: Array<'click' | 'hover' | 'contextMenu'> = ['click'];

const IS_MAC = /mac/i.test(globalThis.navigator?.platform ?? '');

/// Tooltip suffix for a dock shortcut — `Ctrl+Shift+X` on Windows/Linux,
/// `⌘⇧X` on macOS. The key shown is the physical key (`-` / `=` for
/// volume), even though `event.key` reports the shifted glyph for those.
function withShortcut(title: string, key: string): string {
  const chord = IS_MAC ? `⌘⇧${key}` : `Ctrl+Shift+${key}`;
  return `${title} (${chord})`;
}

/**
 * Renders the floating hardware-control dock.
 *
 * @param props - The {@link HardwareControlsProps} for the component.
 * @returns The dock element.
 */
export function HardwareControls({
  t,
  actions,
  disabled,
  busyKey,
  streaming,
  onStartPreview,
  onStopPreview,
}: HardwareControlsProps): React.ReactElement {
  const groups: DockButton[][] = [
    [
      { key: 'back', title: withShortcut(t('livePreviewBtnBack'), 'B'), icon: <Codicon name="arrow-left" />, onClick: actions.back },
      { key: 'home', title: withShortcut(t('livePreviewBtnHome'), 'H'), icon: <Codicon name="home" />, onClick: actions.home },
      { key: 'recent', title: withShortcut(t('livePreviewBtnRecent'), 'T'), icon: <Codicon name="list-unordered" />, onClick: actions.recent },
    ],
    [
      { key: 'vol-down', title: withShortcut(t('livePreviewBtnVolumeDown'), '-'), icon: <Codicon name="chevron-down" />, onClick: actions.volumeDown },
      { key: 'vol-up', title: withShortcut(t('livePreviewBtnVolumeUp'), '='), icon: <Codicon name="chevron-up" />, onClick: actions.volumeUp },
      { key: 'power', title: withShortcut(t('livePreviewBtnPower'), 'P'), icon: <Codicon name="stop-circle" />, onClick: actions.power },
    ],
    [
      { key: 'rotate', title: withShortcut(t('livePreviewBtnRotate'), 'R'), icon: <Codicon name="refresh" />, onClick: actions.rotate },
      { key: 'screenshot', title: withShortcut(t('livePreviewBtnScreenshot'), 'S'), icon: <Codicon name="device-camera" />, onClick: actions.screenshot },
    ],
  ];

  const overflowItems = useMemo<NonNullable<MenuProps['items']>>(() => {
    const items: NonNullable<MenuProps['items']> = [
      {
        key: 'screen-on',
        label: t('livePreviewBtnScreenOn'),
        icon: <Codicon name="device-desktop" />,
      },
      {
        key: 'screen-off',
        label: t('livePreviewBtnScreenOff'),
        icon: <Codicon name="device-mobile" />,
      },
    ];
    if (onStartPreview && onStopPreview) {
      items.push(
        { type: 'divider' },
        {
          key: 'stream-toggle',
          label: streaming ? t('livePreviewStop') : t('livePreviewStart'),
          icon: <Codicon name={streaming ? 'debug-stop' : 'play-circle'} />,
        },
      );
    }
    return items;
  }, [t, streaming, onStartPreview, onStopPreview]);

  const overflowMenu = useMemo<MenuProps>(
    () => ({
      items: overflowItems,
      onClick: ({ key }) => {
        if (key === 'screen-on') actions.screenOn();
        else if (key === 'screen-off') actions.screenOff();
        else if (key === 'stream-toggle') {
          if (streaming) onStopPreview?.();
          else onStartPreview?.();
        }
      },
    }),
    [overflowItems, actions, streaming, onStartPreview, onStopPreview],
  );

  const dockDisabled = disabled || busyKey != null;

  return (
    <div className="live-preview-dock" data-testid="live-preview-dock">
      {groups.map((group, groupIndex) => (
        <div className="live-preview-dock-group" key={`group-${groupIndex}`}>
          {groupIndex > 0 ? <span className="live-preview-dock-divider" /> : null}
          {group.map((btn) => (
            <Tooltip key={btn.key} title={btn.title} mouseEnterDelay={0.3}>
              <button
                type="button"
                className="live-preview-dock-btn"
                onClick={btn.onClick}
                disabled={dockDisabled}
                aria-label={btn.title}
                data-testid={`live-preview-btn-${btn.key}`}
              >
                {busyKey === btn.key ? <Codicon name="loading" spin /> : btn.icon}
              </button>
            </Tooltip>
          ))}
        </div>
      ))}
      <div className="live-preview-dock-group">
        <span className="live-preview-dock-divider" />
        <Dropdown menu={overflowMenu} trigger={MENU_TRIGGER} placement="topRight">
          <button
            type="button"
            className="live-preview-dock-btn"
            aria-label={t('livePreviewMoreActions')}
            data-testid="live-preview-btn-more"
          >
            <Codicon name="ellipsis" />
          </button>
        </Dropdown>
      </div>
    </div>
  );
}
