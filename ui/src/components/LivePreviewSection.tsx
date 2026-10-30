/**
 * Live Preview section component for the admin UI.
 *
 * Streams live screen mirrors of connected Android devices using the
 * scrcpy protocol: the Tauri backend pushes/starts the scrcpy server
 * on-device and relays raw H.264 packets over per-panel native binary
 * `Channel<Vec<u8>>`s (`start_live_preview`); the WebCodecs decoder
 * (`@yume-chan/scrcpy-decoder-webcodecs`) renders them to a canvas.
 * Click/drag on a canvas sends touch input back to the device via
 * short `inject_touch` / `inject_back` invoke commands.
 *
 * Each open device gets its own tab in the tab strip: every open serial
 * renders an independent {@link LivePreviewPanel} with its own session.
 * Inactive panels stay mounted (hidden via CSS), so switching tabs never
 * tears down a stream — only the close button ends a session.
 */
import { Dropdown, Typography, type MenuProps } from 'antd';
import type React from 'react';
import { memo, useCallback, useMemo, useState } from 'react';
import type { LivePreviewActions } from '../hooks/useLivePreview.js';
import type { ScrcpyStartupStatus } from '../types.js';
import type { LivePreviewDevice } from '../utils/livePreviewDevices.js';
import { HardwareControls } from './HardwareControls.js';
import { LivePreviewPanel } from './LivePreviewPanel.js';
import { Codicon, CollapsibleSection, EmptyText, SectionTitle } from './ui/index.js';

// Re-exported for backward compatibility — the implementation lives in
// `../utils/livePreviewDevices.js` so callers (e.g. App.tsx) don't have to
// statically import this module and pull the decoder into the initial bundle.
export type { LivePreviewDevice } from '../utils/livePreviewDevices.js';
export { buildLivePreviewDevices } from '../utils/livePreviewDevices.js';

const CLICK_TRIGGER: Array<'click' | 'hover' | 'contextMenu'> = ['click'];
const ADD_MENU_EMPTY_KEY = '__live-preview-empty__';

const NOOP_ACTION = (): void => {};
/// Hardware-strip callbacks for the no-device empty state — every button is
/// rendered disabled, so these are never invoked.
const DISABLED_HW_ACTIONS: LivePreviewActions = {
  back: NOOP_ACTION,
  home: NOOP_ACTION,
  recent: NOOP_ACTION,
  power: NOOP_ACTION,
  volumeUp: NOOP_ACTION,
  volumeDown: NOOP_ACTION,
  screenshot: NOOP_ACTION,
  rotate: NOOP_ACTION,
  screenOn: NOOP_ACTION,
  screenOff: NOOP_ACTION,
};

/**
 * Props for the {@link LivePreviewSection} component.
 */
export interface LivePreviewSectionProps {
  /** Translation function for the active locale. */
  t: (key: string) => string;
  /** Whether the section body is currently collapsed. */
  collapsed: boolean;
  /** Callback invoked when the user clicks the collapse/expand toggle. */
  onToggleCollapse: () => void;
  /** Currently connected devices (from active sessions and running emulators). */
  devices: LivePreviewDevice[];
  /** Serials with an open preview tab (one panel each, unlimited). */
  openSerials: string[];
  /** Serial of the currently active preview tab. */
  activeSerial: string | null;
  /** Activate the tab for the given serial. */
  onActivatePreview: (serial: string) => void;
  /** Open a new preview tab for the given serial (deduped upstream). */
  onOpenPreview: (serial: string) => void;
  /** Close the preview tab for the given serial. */
  onClosePreview: (serial: string) => void;
  /** Backend-reported startup progress per serial — drives each panel's
   * centered boot/startup overlay while its preview is being established. */
  startupBySerial?: ReadonlyMap<string, ScrcpyStartupStatus>;
}

/**
 * Renders the "Running Devices" live preview tool window.
 *
 * @param props - The {@link LivePreviewSectionProps} for the component.
 * @returns The live preview section JSX element.
 */
export const LivePreviewSection = memo(
  ({
    t,
    collapsed,
    onToggleCollapse,
    devices,
    openSerials,
    activeSerial,
    onActivatePreview,
    onOpenPreview,
    onClosePreview,
    startupBySerial,
  }: LivePreviewSectionProps): React.ReactElement => {
    const isSupported = typeof globalThis.VideoDecoder !== 'undefined';

    /// DOM node of the tab strip — panels portal their tab buttons into it.
    /// Stored in state (not a ref) so panels re-render once it mounts.
    const [tabStripEl, setTabStripEl] = useState<HTMLDivElement | null>(null);

    // Devices without an open tab are offered in the add-preview menu.
    const deviceOptions = useMemo(
      () =>
        devices
          .filter((device) => !openSerials.includes(device.serial))
          .map((device) => ({ value: device.serial, label: device.label })),
      [devices, openSerials],
    );

    const labelFor = useMemo(
      () => new Map(devices.map((device) => [device.serial, device.label])),
      [devices],
    );

    // The effective active tab: the requested serial when it is still open,
    // otherwise the most recently opened one. Keeps a visible panel active
    // for the single render before upstream state catches up.
    const effectiveActive =
      activeSerial != null && openSerials.includes(activeSerial)
        ? activeSerial
        : (openSerials[openSerials.length - 1] ?? null);

    const addMenuItems = useMemo<NonNullable<MenuProps['items']>>(
      () =>
        deviceOptions.length === 0
          ? [
              {
                key: ADD_MENU_EMPTY_KEY,
                disabled: true,
                label:
                  devices.length === 0
                    ? t('livePreviewNoDevices')
                    : t('livePreviewAllDevicesOpen'),
              },
            ]
          : deviceOptions.map((device) => ({
              key: device.value,
              label: device.label,
              icon: <Codicon name="device-mobile" />,
            })),
      [deviceOptions, devices.length, t],
    );

    const handleAddMenuClick = useCallback<NonNullable<MenuProps['onClick']>>(
      ({ key }) => {
        if (key !== ADD_MENU_EMPTY_KEY) onOpenPreview(String(key));
      },
      [onOpenPreview],
    );

    const addMenu = useMemo(
      () => ({ items: addMenuItems, onClick: handleAddMenuClick }),
      [addMenuItems, handleAddMenuClick],
    );

    return (
      <CollapsibleSection
        className="is-fill live-preview-section"
        title={
          <SectionTitle icon={<Codicon name="device-mobile" />} iconTone="livepreview">
            {t('livePreviewTitle')}
          </SectionTitle>
        }
        collapsed={collapsed}
        onToggle={onToggleCollapse}
        t={t}
      >
        {!isSupported ? (
          <Typography.Text type="warning" className="live-preview-unsupported">
            {t('livePreviewUnsupportedBrowser')}
          </Typography.Text>
        ) : (
          <div className="live-preview-body-wrap">
            <div className="live-preview-tabbar">
              <div className="live-preview-tabs" role="tablist" ref={setTabStripEl} />
              <Dropdown menu={addMenu} trigger={CLICK_TRIGGER} placement="bottomLeft">
                <button
                  type="button"
                  className="live-preview-tab live-preview-add"
                  title={t('livePreviewNewPreview')}
                >
                  <Codicon name="add" />
                  <span className="live-preview-add-label">{t('livePreviewNewPreview')}</span>
                </button>
              </Dropdown>
            </div>

            {openSerials.length === 0 ? (
              <div className="live-preview-body">
                <div className="live-preview-stage">
                  <div className="live-preview-empty">
                    <EmptyText>
                      {devices.length === 0
                        ? t('livePreviewNoDevices')
                        : t('livePreviewSelectDevice')}
                    </EmptyText>
                  </div>
                </div>
                <HardwareControls t={t} actions={DISABLED_HW_ACTIONS} disabled />
              </div>
            ) : (
              <div className="live-preview-tabpanels">
                {openSerials.map((serial) => (
                  <LivePreviewPanel
                    key={serial}
                    t={t}
                    serial={serial}
                    label={labelFor.get(serial) ?? serial}
                    active={serial === effectiveActive}
                    tabStrip={tabStripEl}
                    startup={startupBySerial?.get(serial)}
                    onActivate={onActivatePreview}
                    onClose={onClosePreview}
                  />
                ))}
              </div>
            )}

            {openSerials.length > 0 && (
              <Typography.Paragraph className="live-preview-hint" type="secondary">
                {t('livePreviewControlHint')}
              </Typography.Paragraph>
            )}
          </div>
        )}
      </CollapsibleSection>
    );
  },
);
