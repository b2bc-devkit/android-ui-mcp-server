/**
 * Emulators section component for the admin UI.
 *
 * Lists the Android Virtual Devices (AVDs) configured on this machine
 * (via the server's `emulators.list` command, backed by
 * `avdmanager`/`emulator`), cross-referenced with any currently running
 * instances, and lets the user start, stop, rename, delete, or jump to the
 * Live Preview of a given AVD.
 *
 * Row markup lives in {@link EmulatorRow}, mutations in
 * {@link useEmulatorActions}, the rename dialog in
 * {@link RenameEmulatorModal}, and the create flow in
 * {@link CreateEmulatorWizard}.
 */
import { Card, Skeleton, Space, Typography } from 'antd';
import type React from 'react';
import { memo, useCallback, useMemo, useState } from 'react';
import { useEmulatorActions, type EmulatorActionToasts } from '../hooks/useEmulatorActions.js';
import type { EmulatorAvd } from '../hooks/useEmulators.js';
import type { UiEventBus } from '../hooks/useUiEvents.js';
import { CreateEmulatorWizard } from './CreateEmulatorWizard.js';
import { EmulatorRow } from './EmulatorRow.js';
import { RenameEmulatorModal } from './RenameEmulatorModal.js';
import { Codicon, CollapsibleSection, EmptyText, IconButton, SectionTitle } from './ui/index.js';
import { FULL_WIDTH_STYLE } from '../utils/styles.js';

const SKELETON_PARAGRAPH_2: { rows: number; width: string[] } = { rows: 2, width: ['40%', '70%'] };
const SKELETON_TITLE_30: { width: string } = { width: '30%' };

const SDK_MISSING_RE = /SDK|avdmanager/i;

/**
 * Props for the {@link EmulatorsSection} component.
 */
export interface EmulatorsSectionProps extends EmulatorActionToasts {
  /** Translation function for the active locale. */
  t: (key: string) => string;
  /** Whether the section body is currently collapsed. */
  collapsed: boolean;
  /** Callback invoked when the user clicks the collapse/expand toggle. */
  onToggleCollapse: () => void;
  /** Invoked when the user wants to preview a given emulator's running serial. */
  onPreviewDevice?: (serial: string) => void;
  /** Current AVD list (pushed over the native event channel by the backend). */
  avds: EmulatorAvd[];
  /** Last error from listing AVDs, if any (e.g. SDK missing). */
  listError: string | null;
  /** Whether the AVD list is currently loading/refreshing. */
  loading: boolean;
  /** Force an immediate refresh of the AVD list. */
  onRefresh: () => void;
  /** UI event bus ref — used to subscribe to install progress events. */
  eventBusRef: React.RefObject<UiEventBus | null>;
}

/**
 * Renders the "Emulators" section of the admin UI.
 *
 * @param props - The {@link EmulatorsSectionProps} for the component.
 * @returns The emulators section JSX element.
 */
export const EmulatorsSection = memo(({
  t,
  collapsed,
  onToggleCollapse,
  showSuccess,
  showInfo,
  showError,
  onPreviewDevice,
  avds,
  listError,
  loading,
  onRefresh,
  eventBusRef,
}: EmulatorsSectionProps): React.ReactElement => {
  const [createWizardOpen, setCreateWizardOpen] = useState(false);

  const sdkMissing = !!listError && SDK_MISSING_RE.test(listError);

  const actions = useEmulatorActions({
    t,
    showSuccess,
    showInfo,
    showError,
    onRefresh,
    avds,
    // Starting an AVD auto-opens its live preview once ADB registers it.
    onStarted: onPreviewDevice,
  });

  const onRefreshClick = useCallback(
    (e: React.MouseEvent) => {
      e.stopPropagation();
      console.debug('[EmulatorsSection] action: refresh AVD list');
      onRefresh();
    },
    [onRefresh],
  );

  const onCreateClick = useCallback((e: React.MouseEvent) => {
    e.stopPropagation();
    console.debug('[EmulatorsSection] action: open create emulator wizard');
    setCreateWizardOpen(true);
  }, []);

  const onCreateClose = useCallback(() => {
    console.debug('[EmulatorsSection] create wizard closed');
    setCreateWizardOpen(false);
  }, []);

  const onCreateSuccess = useCallback(() => {
    console.debug('[EmulatorsSection] create wizard success, refreshing');
    onRefresh();
  }, [onRefresh]);

  const existingNames = useMemo(() => avds.map((a) => a.name), [avds]);

  return (
    <CollapsibleSection
      className="stacked-section emulators-section"
      title={<SectionTitle icon={<Codicon name="device-mobile" />} iconTone="emulators">{t('emulatorsTitle')}</SectionTitle>}
      collapsed={collapsed}
      onToggle={onToggleCollapse}
      t={t}
      extra={
        <>
          <IconButton
            tone="accent"
            icon={<Codicon name="add" />}
            onClick={onCreateClick}
            disabled={sdkMissing}
            title={t('emulatorsCreate')}
          />
          <IconButton
            icon={<Codicon name="refresh" />}
            onClick={onRefreshClick}
            loading={loading}
            title={t('emulatorsRefresh')}
          />
        </>
      }
    >
      {loading && avds.length === 0 && (
        <Space
          direction="vertical"
          size={12}
          style={FULL_WIDTH_STYLE}
          className="emulators-loading"
        >
          {[0, 1, 2].map((i) => (
            <Card key={i} size="small" className="emulator-card">
              <Skeleton
                active
                avatar={false}
                paragraph={SKELETON_PARAGRAPH_2}
                title={SKELETON_TITLE_30}
              />
            </Card>
          ))}
        </Space>
      )}

      {!loading && sdkMissing && !listError && (
        <EmptyText>{t('emulatorsSdkMissing')}</EmptyText>
      )}

      {!loading && listError && (
        <EmptyText danger className="list-error">
          {listError}
        </EmptyText>
      )}

      {!loading && !sdkMissing && !listError && avds.length === 0 && (
        <div className="emulators-empty-state">
          <Codicon name="device-mobile" className="emulators-empty-icon" />
          <EmptyText>{t('emulatorsNone')}</EmptyText>
          <Typography.Text type="secondary" className="emulators-empty-hint">
            {t('emulatorsDescription')}
          </Typography.Text>
        </div>
      )}

      <Space direction="vertical" size={10} style={FULL_WIDTH_STYLE}>
        {avds.map((avd) => (
          <EmulatorRow
            key={avd.name}
            avd={avd}
            t={t}
            pendingActions={actions.pendingActions}
            onStart={actions.handleStart}
            onStop={actions.handleStop}
            onDelete={actions.handleDelete}
            onRename={actions.openRenameModal}
            onPreviewDevice={onPreviewDevice}
          />
        ))}
      </Space>

      <RenameEmulatorModal
        t={t}
        open={actions.renameTarget !== null}
        value={actions.renameValue}
        onChange={actions.setRenameValue}
        onSubmit={actions.submitRename}
        onCancel={actions.cancelRename}
        confirmLoading={
          actions.renameTarget
            ? actions.pendingActions.has(`rename:${actions.renameTarget.name}`)
            : false
        }
      />

      <CreateEmulatorWizard
        t={t}
        open={createWizardOpen}
        onClose={onCreateClose}
        onSuccess={onCreateSuccess}
        showError={showError}
        showSuccess={showSuccess}
        showInfo={showInfo}
        existingNames={existingNames}
        eventBusRef={eventBusRef}
      />
    </CollapsibleSection>
  );
});
