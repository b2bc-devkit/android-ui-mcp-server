/**
 * Emulators section component for the admin UI.
 *
 * Lists the Android Virtual Devices (AVDs) configured on this machine
 * (via the server's `/emulators` endpoint, backed by `avdmanager`/`emulator`),
 * cross-referenced with any currently running instances, and lets the user
 * start, stop, rename, delete, or jump to the Live Preview of a given AVD.
 */

import {
  DeleteOutlined,
  EditOutlined,
  EyeOutlined,
  MobileOutlined,
  PlayCircleOutlined,
  PlusOutlined,
  ReloadOutlined,
  StopOutlined,
} from '@ant-design/icons';
import { Card, Input, Modal, Skeleton, Space, Tag, Typography } from 'antd';
import type React from 'react';
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import type { UiEventBus } from '../hooks/useUiEvents.js';
import { nativeClient } from '../nativeClient.js';
import { formatTemplate } from '../utils/formatHelpers.js';
import { AppButton } from './AppButton.js';
import { CollapsibleSection } from './CollapsibleSection.js';
import { CreateEmulatorWizard } from './CreateEmulatorWizard.js';

const FULL_WIDTH_STYLE: React.CSSProperties = { width: '100%' };
const SKELETON_PARAGRAPH_2: { rows: number; width: string[] } = { rows: 2, width: ['40%', '70%'] };
const SKELETON_TITLE_30: { width: string } = { width: '30%' };
const LIST_ERROR_STYLE: React.CSSProperties = { display: 'block', whiteSpace: 'pre-wrap' };
const INPUT_MARGIN_TOP_8_STYLE: React.CSSProperties = { marginTop: 8 };

/** A single Android Virtual Device, as reported by the server's `/emulators` endpoint. */
interface EmulatorAvd {
  name: string;
  path: string | null;
  target: string | null;
  based: string | null;
  tagAbi: string | null;
  running: boolean;
  serial: string | null;
}

const SDK_MISSING_RE = /SDK|avdmanager/i;

/**
 * Props for the {@link EmulatorsSection} component.
 */
export interface EmulatorsSectionProps {
  /** Translation function for the active locale. */
  t: (key: string) => string;
  /** Whether the section body is currently collapsed. */
  collapsed: boolean;
  /** Callback invoked when the user clicks the collapse/expand toggle. */
  onToggleCollapse: () => void;
  /** Displays a success toast. */
  showSuccess: (title: string) => void;
  /** Displays an info toast. */
  showInfo: (title: string) => void;
  /** Displays an error toast with a Details button. */
  showError: (
    title: string,
    details?: string | Error | unknown,
    options?: { t?: (key: string) => string },
  ) => void;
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
 * Renders the "Emulatory" section of the admin UI: a list of AVDs with
 * start/stop/rename/delete controls.
 *
 * @param props - The {@link EmulatorsSectionProps} for the component.
 * @returns The emulators section JSX element.
 */
export function EmulatorsSection({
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
}: EmulatorsSectionProps): React.ReactElement {
  const [actionInFlight, setActionInFlight] = useState<string | null>(null);
  const [renameTarget, setRenameTarget] = useState<EmulatorAvd | null>(null);
  const [renameValue, setRenameValue] = useState('');
  const [createWizardOpen, setCreateWizardOpen] = useState(false);
  const mountedRef = useRef(true);
  useEffect(() => {
    console.debug('[EmulatorsSection] effect: mount');
    mountedRef.current = true;
    return () => {
      console.debug('[EmulatorsSection] effect: unmount');
      mountedRef.current = false;
    };
  }, []);

  const sdkMissing = !!listError && SDK_MISSING_RE.test(listError);

  const onRefreshClick = useCallback(
    (e: React.MouseEvent) => {
      e.stopPropagation();
      console.debug('[EmulatorsSection] action: refresh AVD list');
      onRefresh();
    },
    [onRefresh],
  );

  const onRenameCancel = useCallback(() => {
    console.debug('[EmulatorsSection] action: rename cancelled');
    setRenameTarget(null);
  }, []);

  const onRenameValueChange = useCallback((e: React.ChangeEvent<HTMLInputElement>) => {
    setRenameValue(e.target.value);
  }, []);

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

  const handleStart = useCallback(async (avd: EmulatorAvd) => {
    console.debug('[EmulatorsSection] starting emulator: ', avd.name);
    const key = `start:${avd.name}`;
    setActionInFlight(key);
    try {
      const data = await nativeClient.command<{ success: boolean; error?: string }>(
        'emulators.start',
        {
          name: avd.name,
        },
      );
      if (!data.success) throw new Error(data.error || 'Failed');
      console.debug('[EmulatorsSection] emulator started successfully: ', avd.name);
      if (mountedRef.current) {
        showInfo(t('emulatorsActionStarted'));
        onRefresh();
      }
    } catch (error) {
      console.error('[EmulatorsSection] failed to start emulator: ', error);
      if (mountedRef.current) showError(t('emulatorsActionError'), error, { t });
    } finally {
      if (mountedRef.current) setActionInFlight(null);
    }
  }, [showInfo, onRefresh, showError, t]);

  const handleStop = useCallback(async (avd: EmulatorAvd) => {
    if (!avd.serial) return;
    console.debug('[EmulatorsSection] stopping emulator: ', avd.name, { serial: avd.serial });
    const key = `stop:${avd.name}`;
    setActionInFlight(key);
    try {
      const data = await nativeClient.command<{ success: boolean; error?: string }>(
        'emulators.stop',
        {
          name: avd.name,
          serial: avd.serial,
        },
      );
      if (!data.success) throw new Error(data.error || 'Failed');
      console.debug('[EmulatorsSection] emulator stopped successfully: ', avd.name);
      if (mountedRef.current) {
        showSuccess(t('emulatorsActionStopped'));
        onRefresh();
      }
    } catch (error) {
      console.error('[EmulatorsSection] failed to stop emulator: ', error);
      if (mountedRef.current) showError(t('emulatorsActionError'), error, { t });
    } finally {
      if (mountedRef.current) setActionInFlight(null);
    }
  }, [showSuccess, onRefresh, showError, t]);

  const handleDelete = useCallback((avd: EmulatorAvd) => {
    console.debug('[EmulatorsSection] delete confirm dialog: ', avd.name);
    Modal.confirm({
      title: t('emulatorsDeleteConfirmTitle'),
      content: formatTemplate(t('emulatorsDeleteConfirmContent'), { name: avd.name }),
      okType: 'danger',
      okText: t('emulatorsDelete'),
      cancelText: t('close'),
      onOk: async () => {
        console.debug('[EmulatorsSection] deleting emulator: ', avd.name);
        const key = `delete:${avd.name}`;
        setActionInFlight(key);
        try {
          const data = await nativeClient.command<{ success: boolean; error?: string }>(
            'emulators.delete',
            {
              name: avd.name,
            },
          );
          if (!data.success) throw new Error(data.error || 'Failed');
          console.debug('[EmulatorsSection] emulator deleted successfully: ', avd.name);
          if (mountedRef.current) {
            showSuccess(t('emulatorsActionDeleted'));
            onRefresh();
          }
        } catch (error) {
          console.error('[EmulatorsSection] failed to delete emulator: ', error);
          if (mountedRef.current) showError(t('emulatorsActionError'), error, { t });
        } finally {
          if (mountedRef.current) setActionInFlight(null);
        }
      },
    });
  }, [showSuccess, onRefresh, showError, t]);

  const openRenameModal = useCallback((avd: EmulatorAvd) => {
    console.debug('[EmulatorsSection] action: open rename modal for: ', avd.name);
    setRenameTarget(avd);
    setRenameValue(avd.name);
  }, []);

  const submitRename = useCallback(async () => {
    if (!renameTarget) return;
    const newName = renameValue.trim();
    if (!newName || newName === renameTarget.name) {
      setRenameTarget(null);
      return;
    }
    console.debug('[EmulatorsSection] renaming emulator: ', renameTarget.name, '→', newName);
    const key = `rename:${renameTarget.name}`;
    setActionInFlight(key);
    try {
      const data = await nativeClient.command<{ success: boolean; error?: string }>(
        'emulators.rename',
        {
          name: renameTarget.name,
          newName,
        },
      );
      if (!data.success) throw new Error(data.error || 'Failed');
      console.debug('[EmulatorsSection] emulator renamed successfully: ', renameTarget.name, '→', newName);
      if (mountedRef.current) {
        showSuccess(t('emulatorsActionRenamed'));
        setRenameTarget(null);
        onRefresh();
      }
    } catch (error) {
      console.error('[EmulatorsSection] failed to rename emulator: ', error);
      if (mountedRef.current) showError(t('emulatorsActionError'), error, { t });
    } finally {
      if (mountedRef.current) setActionInFlight(null);
    }
  }, [renameTarget, renameValue, showSuccess, t, onRefresh, showError]);

  return (
    <CollapsibleSection
      className="stacked-section emulators-section"
      title={
        <Space>
          <MobileOutlined className="section-title-icon section-title-icon-emulators" />
          {t('emulatorsTitle')}
        </Space>
      }
      collapsed={collapsed}
      onToggle={onToggleCollapse}
      t={t}
      extra={
        <Space>
          <AppButton
            size="small"
            type="primary"
            icon={<PlusOutlined />}
            onClick={onCreateClick}
            disabled={sdkMissing}
          >
            {t('emulatorsCreate')}
          </AppButton>
          <AppButton
            size="small"
            icon={<ReloadOutlined />}
            onClick={onRefreshClick}
            loading={loading}
          >
            {t('emulatorsRefresh')}
          </AppButton>
        </Space>
      }
    >
      <Typography.Paragraph className="emulators-description">
        {t('emulatorsDescription')}
      </Typography.Paragraph>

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
        <Typography.Text type="secondary">{t('emulatorsSdkMissing')}</Typography.Text>
      )}

      {!loading && listError && (
        <Typography.Text type="danger" style={LIST_ERROR_STYLE}>
          {listError}
        </Typography.Text>
      )}

      {!loading && !sdkMissing && !listError && avds.length === 0 && (
        <Typography.Text type="secondary">{t('emulatorsNone')}</Typography.Text>
      )}

      <Space direction="vertical" size={10} style={FULL_WIDTH_STYLE}>
        {avds.map((avd) => {
          const startKey = `start:${avd.name}`;
          const stopKey = `stop:${avd.name}`;
          const deleteKey = `delete:${avd.name}`;
          return (
            <EmulatorCard
              key={avd.name}
              avd={avd}
              t={t}
              startKey={startKey}
              stopKey={stopKey}
              deleteKey={deleteKey}
              actionInFlight={actionInFlight}
              handleStart={handleStart}
              handleStop={handleStop}
              handleDelete={handleDelete}
              openRenameModal={openRenameModal}
              onPreviewDevice={onPreviewDevice}
            />
          );
        })}
      </Space>

      <Modal
        title={t('emulatorsRenameTitle')}
        open={renameTarget !== null}
        onOk={submitRename}
        onCancel={onRenameCancel}
        okText={t('emulatorsRename')}
        cancelText={t('close')}
        confirmLoading={renameTarget ? actionInFlight === `rename:${renameTarget.name}` : false}
      >
        <Typography.Text>{t('emulatorsRenameNewNameLabel')}</Typography.Text>
        <Input
          value={renameValue}
          onChange={onRenameValueChange}
          onPressEnter={submitRename}
          autoFocus
          style={INPUT_MARGIN_TOP_8_STYLE}
        />
      </Modal>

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
}

interface EmulatorCardProps {
  avd: EmulatorAvd;
  t: (key: string) => string;
  startKey: string;
  stopKey: string;
  deleteKey: string;
  actionInFlight: string | null;
  handleStart: (avd: EmulatorAvd) => Promise<void>;
  handleStop: (avd: EmulatorAvd) => Promise<void>;
  handleDelete: (avd: EmulatorAvd) => void;
  openRenameModal: (avd: EmulatorAvd) => void;
  onPreviewDevice?: (serial: string) => void;
}

function EmulatorCard({
  avd,
  t,
  startKey,
  stopKey,
  deleteKey,
  actionInFlight,
  handleStart,
  handleStop,
  handleDelete,
  openRenameModal,
  onPreviewDevice,
}: EmulatorCardProps): React.ReactElement {
  const onStopClick = useCallback(() => handleStop(avd), [handleStop, avd]);
  const onStartClick = useCallback(() => handleStart(avd), [handleStart, avd]);
  const onPreviewClick = useCallback(() => {
    const serial = avd.serial;
    if (serial) {
      console.debug('[EmulatorsSection] action: preview device: ', serial);
      onPreviewDevice?.(serial);
    }
  }, [avd.serial, onPreviewDevice]);
  const onRenameClick = useCallback(() => openRenameModal(avd), [openRenameModal, avd]);
  const onDeleteClick = useCallback(() => handleDelete(avd), [handleDelete, avd]);

  return (
    <Card size="small" className="emulator-card">
      <div className="emulator-card-row">
        <div className="emulator-card-body">
          <Space size={8} wrap>
            <Typography.Text strong>{avd.name}</Typography.Text>
            <Tag color={avd.running ? 'success' : 'default'}>
              {avd.running ? t('emulatorsStatusRunning') : t('emulatorsStatusStopped')}
            </Tag>
          </Space>
          <Typography.Text type="secondary" className="emulator-card-target">
            {[avd.based, avd.tagAbi].filter(Boolean).join(' • ') || avd.target || '—'}
          </Typography.Text>
        </div>
        <Space wrap className="emulator-action-buttons">
          {avd.running ? (
            <AppButton
              size="small"
              danger
              icon={<StopOutlined />}
              onClick={onStopClick}
              loading={actionInFlight === stopKey}
              disabled={actionInFlight !== null}
            >
              {t('emulatorsStop')}
            </AppButton>
          ) : (
            <AppButton
              size="small"
              type="primary"
              icon={<PlayCircleOutlined />}
              onClick={onStartClick}
              loading={actionInFlight === startKey}
              disabled={actionInFlight !== null}
            >
              {t('emulatorsStart')}
            </AppButton>
          )}
          {avd.running && avd.serial && onPreviewDevice ? (
            <AppButton
              size="small"
              icon={<EyeOutlined />}
              onClick={onPreviewClick}
              disabled={actionInFlight !== null}
            >
              {t('emulatorsPreview')}
            </AppButton>
          ) : null}
          <AppButton
            size="small"
            icon={<EditOutlined />}
            onClick={onRenameClick}
            disabled={actionInFlight !== null || avd.running}
            title={avd.running ? t('emulatorsStop') : undefined}
          >
            {t('emulatorsRename')}
          </AppButton>
          <AppButton
            size="small"
            danger
            icon={<DeleteOutlined />}
            onClick={onDeleteClick}
            loading={actionInFlight === deleteKey}
            disabled={actionInFlight !== null || avd.running}
          >
            {t('emulatorsDelete')}
          </AppButton>
        </Space>
      </div>
    </Card>
  );
}
