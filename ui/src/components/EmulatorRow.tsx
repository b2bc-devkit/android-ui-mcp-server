/**
 * `EmulatorRow` — a single dense row in the AVD list, composed from the
 * shared {@link ListRow} / {@link StatusDot} / {@link IconButton} /
 * {@link MoreActionsButton} primitives.
 *
 * Row layout: device icon, name + status dot, target/ABI subtitle, then
 * right-aligned actions (start/stop, preview, kebab menu with rename/delete).
 */
import type { MenuProps } from 'antd';
import type React from 'react';
import { useCallback, useMemo } from 'react';
import type { EmulatorAvd } from '../hooks/useEmulators.js';
import { Codicon, IconButton, ListRow, MoreActionsButton, StatusDot } from './ui/index.js';

/**
 * Props for the {@link EmulatorRow} component.
 */
export interface EmulatorRowProps {
  /** The AVD to render. */
  avd: EmulatorAvd;
  /** Translation function for the active locale. */
  t: (key: string) => string;
  /** In-flight action keys (`start:<name>` / `stop:<name>` / `delete:<name>` / `rename:<name>`). */
  pendingActions: ReadonlySet<string>;
  /** Start the emulator. */
  onStart: (avd: EmulatorAvd) => Promise<void>;
  /** Stop the emulator. */
  onStop: (avd: EmulatorAvd) => Promise<void>;
  /** Delete the emulator (shows a confirm dialog). */
  onDelete: (avd: EmulatorAvd) => void;
  /** Open the rename modal for this emulator. */
  onRename: (avd: EmulatorAvd) => void;
  /** Jump to the live preview for this emulator's running serial. */
  onPreviewDevice?: (serial: string) => void;
}

/**
 * Renders one emulator row.
 *
 * @param props - The {@link EmulatorRowProps} for the component.
 * @returns The row element.
 */
export function EmulatorRow({
  avd,
  t,
  pendingActions,
  onStart,
  onStop,
  onDelete,
  onRename,
  onPreviewDevice,
}: EmulatorRowProps): React.ReactElement {
  const onStopClick = useCallback(() => onStop(avd), [onStop, avd]);
  const onStartClick = useCallback(() => onStart(avd), [onStart, avd]);
  const onPreviewClick = useCallback(() => {
    const serial = avd.serial;
    if (serial) {
      console.debug('[EmulatorRow] action: preview device: ', serial);
      onPreviewDevice?.(serial);
    }
  }, [avd.serial, onPreviewDevice]);
  const onRenameClick = useCallback(() => onRename(avd), [onRename, avd]);
  const onDeleteClick = useCallback(() => onDelete(avd), [onDelete, avd]);

  const menuItems = useMemo<NonNullable<MenuProps['items']>>(() => {
    const items: NonNullable<MenuProps['items']> = [];
    if (avd.running && avd.serial && onPreviewDevice) {
      items.push({ key: 'preview', label: t('emulatorsPreview'), icon: <Codicon name="eye" /> });
    }
    items.push({
      key: 'rename',
      label: t('emulatorsRename'),
      icon: <Codicon name="pencil" />,
      disabled: avd.running,
    });
    items.push({
      key: 'delete',
      label: t('emulatorsDelete'),
      icon: <Codicon name="trash" />,
      danger: true,
      disabled: avd.running,
    });
    return items;
  }, [avd.running, avd.serial, onPreviewDevice, t]);

  const onMenuClick = useCallback<NonNullable<MenuProps['onClick']>>(
    ({ key }) => {
      if (key === 'preview') onPreviewClick();
      else if (key === 'rename') onRenameClick();
      else if (key === 'delete') onDeleteClick();
    },
    [onPreviewClick, onRenameClick, onDeleteClick],
  );

  // Only this row's buttons lock while one of its actions is pending —
  // other AVDs stay interactive (e.g. a second emulator can be started
  // while the first one is still booting).
  const busy =
    pendingActions.has(`start:${avd.name}`) ||
    pendingActions.has(`stop:${avd.name}`) ||
    pendingActions.has(`delete:${avd.name}`) ||
    pendingActions.has(`rename:${avd.name}`);

  return (
    <ListRow
      className="device-row emulator-card"
      icon={<Codicon name="device-mobile" />}
      title={
        <>
          {avd.name}
          <StatusDot
            status={avd.running ? 'on' : 'off'}
            title={avd.running ? t('emulatorsStatusRunning') : t('emulatorsStatusStopped')}
          />
        </>
      }
      subtitle={
        <span className="emulator-card-target">
          {[avd.based, avd.tagAbi].filter(Boolean).join(' • ') || avd.target || '—'}
        </span>
      }
      actions={
        <>
          {avd.running ? (
            <IconButton
              tone="danger"
              icon={<Codicon name="debug-stop" />}
              onClick={onStopClick}
              loading={pendingActions.has(`stop:${avd.name}`)}
              disabled={busy}
              title={t('emulatorsStop')}
            />
          ) : (
            <IconButton
              tone="success"
              icon={<Codicon name="play-circle" />}
              onClick={onStartClick}
              loading={pendingActions.has(`start:${avd.name}`)}
              disabled={busy}
              title={t('emulatorsStart')}
            />
          )}
          {avd.running && avd.serial && onPreviewDevice ? (
            <IconButton
              icon={<Codicon name="eye" />}
              onClick={onPreviewClick}
              disabled={busy}
              title={t('emulatorsPreview')}
            />
          ) : null}
          <MoreActionsButton
            items={menuItems}
            onMenuClick={onMenuClick}
            disabled={busy}
            loading={pendingActions.has(`delete:${avd.name}`)}
          />
        </>
      }
    />
  );
}
