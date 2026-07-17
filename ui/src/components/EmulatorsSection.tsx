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
import { Card, Input, Modal, Space, Spin, Tag, Typography } from 'antd';
import type React from 'react';
import { useCallback, useEffect, useRef, useState } from 'react';
import { formatTemplate } from '../utils/formatHelpers.js';
import { AppButton } from './AppButton.js';
import { CollapsibleSection } from './CollapsibleSection.js';
import { CreateEmulatorWizard } from './CreateEmulatorWizard.js';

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
}: EmulatorsSectionProps): React.ReactElement {
  const [avds, setAvds] = useState<EmulatorAvd[]>([]);
  const [loading, setLoading] = useState(false);
  const [sdkMissing, setSdkMissing] = useState(false);
  const [listError, setListError] = useState<string | null>(null);
  const [actionInFlight, setActionInFlight] = useState<string | null>(null);
  const [renameTarget, setRenameTarget] = useState<EmulatorAvd | null>(null);
  const [renameValue, setRenameValue] = useState('');
  const [createWizardOpen, setCreateWizardOpen] = useState(false);
  const mountedRef = useRef(true);
  useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
    };
  }, []);

  const fetchAvds = useCallback(async () => {
    setLoading(true);
    setSdkMissing(false);
    setListError(null);
    try {
      const res = await fetch('/emulators', { cache: 'no-store' });
      const data = (await res.json()) as { success: boolean; avds?: EmulatorAvd[]; error?: string };
      if (!data.success) {
        // Distinguish "SDK not found" from other errors (avdmanager failure, Java version, etc.)
        const msg = data.error || '';
        if (SDK_MISSING_RE.test(msg)) {
          setSdkMissing(true);
        }
        setListError(msg);
        setAvds([]);
        return;
      }
      setAvds(data.avds || []);
    } catch (error: unknown) {
      setSdkMissing(true);
      setAvds([]);
      void error;
    } finally {
      setLoading(false);
    }
  }, []);
  void mountedRef;

  const onRefreshClick = useCallback(
    (e: React.MouseEvent) => {
      e.stopPropagation();
      void fetchAvds();
    },
    [fetchAvds],
  );

  const onRenameCancel = useCallback(() => {
    setRenameTarget(null);
  }, []);

  const onRenameValueChange = useCallback((e: React.ChangeEvent<HTMLInputElement>) => {
    setRenameValue(e.target.value);
  }, []);

  useEffect(() => {
    if (!collapsed) {
      void fetchAvds();
    }
  }, [collapsed, fetchAvds]);

  // Poll for running-state changes while the section is expanded (e.g. an
  // emulator finishing its boot after being started). 30s interval — calling
  // avdmanager.bat every 5s was too aggressive and caused cmd.exe window flashes
  // on Windows + excessive CPU usage.
  useEffect(() => {
    if (collapsed) return;
    const interval = setInterval(() => void fetchAvds(), 30000);
    return () => clearInterval(interval);
  }, [collapsed, fetchAvds]);

  const handleStart = async (avd: EmulatorAvd) => {
    const key = `start:${avd.name}`;
    setActionInFlight(key);
    try {
      const res = await fetch(`/emulators/${encodeURIComponent(avd.name)}/start`, {
        method: 'POST',
      });
      const data = (await res.json()) as { success: boolean; error?: string };
      if (!data.success) throw new Error(data.error || 'Failed');
      if (mountedRef.current) {
        showInfo(t('emulatorsActionStarted'));
        void fetchAvds();
      }
    } catch (error) {
      if (mountedRef.current) showError(t('emulatorsActionError'), error, { t });
    } finally {
      if (mountedRef.current) setActionInFlight(null);
    }
  };

  const handleStop = async (avd: EmulatorAvd) => {
    if (!avd.serial) return;
    const key = `stop:${avd.name}`;
    setActionInFlight(key);
    try {
      const res = await fetch(`/emulators/${encodeURIComponent(avd.name)}/stop`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ serial: avd.serial }),
      });
      const data = (await res.json()) as { success: boolean; error?: string };
      if (!data.success) throw new Error(data.error || 'Failed');
      if (mountedRef.current) {
        showSuccess(t('emulatorsActionStopped'));
        void fetchAvds();
      }
    } catch (error) {
      if (mountedRef.current) showError(t('emulatorsActionError'), error, { t });
    } finally {
      if (mountedRef.current) setActionInFlight(null);
    }
  };

  const handleDelete = (avd: EmulatorAvd) => {
    Modal.confirm({
      title: t('emulatorsDeleteConfirmTitle'),
      content: formatTemplate(t('emulatorsDeleteConfirmContent'), { name: avd.name }),
      okType: 'danger',
      okText: t('emulatorsDelete'),
      cancelText: t('close'),
      onOk: async () => {
        const key = `delete:${avd.name}`;
        setActionInFlight(key);
        try {
          const res = await fetch(`/emulators/${encodeURIComponent(avd.name)}`, {
            method: 'DELETE',
          });
          const data = (await res.json()) as { success: boolean; error?: string };
          if (!data.success) throw new Error(data.error || 'Failed');
          if (mountedRef.current) {
            showSuccess(t('emulatorsActionDeleted'));
            void fetchAvds();
          }
        } catch (error) {
          if (mountedRef.current) showError(t('emulatorsActionError'), error, { t });
        } finally {
          if (mountedRef.current) setActionInFlight(null);
        }
      },
    });
  };

  const openRenameModal = (avd: EmulatorAvd) => {
    setRenameTarget(avd);
    setRenameValue(avd.name);
  };

  const submitRename = useCallback(async () => {
    if (!renameTarget) return;
    const newName = renameValue.trim();
    if (!newName || newName === renameTarget.name) {
      setRenameTarget(null);
      return;
    }
    const key = `rename:${renameTarget.name}`;
    setActionInFlight(key);
    try {
      const res = await fetch(`/emulators/${encodeURIComponent(renameTarget.name)}/rename`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ newName }),
      });
      const data = (await res.json()) as { success: boolean; error?: string };
      if (!data.success) throw new Error(data.error || 'Failed');
      if (mountedRef.current) {
        showSuccess(t('emulatorsActionRenamed'));
        setRenameTarget(null);
        void fetchAvds();
      }
    } catch (error) {
      if (mountedRef.current) showError(t('emulatorsActionError'), error, { t });
    } finally {
      if (mountedRef.current) setActionInFlight(null);
    }
  }, [renameTarget, renameValue, showSuccess, t, fetchAvds, showError]);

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
            // biome-ignore lint/performance/noJsxPropsBind: simple state setter + stopPropagation
            onClick={(e) => {
              e.stopPropagation();
              setCreateWizardOpen(true);
            }}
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
        <div className="emulators-loading">
          <Spin tip={t('emulatorsLoading')} />
        </div>
      )}

      {!loading && sdkMissing && !listError && (
        <Typography.Text type="secondary">{t('emulatorsSdkMissing')}</Typography.Text>
      )}

      {!loading && listError && (
        <Typography.Text type="danger" style={{ display: 'block', whiteSpace: 'pre-wrap' }}>
          {listError}
        </Typography.Text>
      )}

      {!loading && !sdkMissing && !listError && avds.length === 0 && (
        <Typography.Text type="secondary">{t('emulatorsNone')}</Typography.Text>
      )}

      <Space direction="vertical" size={10} style={{ width: '100%' }}>
        {avds.map((avd) => {
          const startKey = `start:${avd.name}`;
          const stopKey = `stop:${avd.name}`;
          const deleteKey = `delete:${avd.name}`;
          return (
            <Card key={avd.name} size="small" className="emulator-card">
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
                      // biome-ignore lint/performance/noJsxPropsBind: handler depends on loop variable avd
                      onClick={() => handleStop(avd)}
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
                      // biome-ignore lint/performance/noJsxPropsBind: handler depends on loop variable avd
                      onClick={() => handleStart(avd)}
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
                      // biome-ignore lint/performance/noJsxPropsBind: handler depends on loop variable avd.serial
                      onClick={() => {
                        const serial = avd.serial;
                        if (serial) onPreviewDevice(serial);
                      }}
                      disabled={actionInFlight !== null}
                    >
                      {t('emulatorsPreview')}
                    </AppButton>
                  ) : null}
                  <AppButton
                    size="small"
                    icon={<EditOutlined />}
                    // biome-ignore lint/performance/noJsxPropsBind: handler depends on loop variable avd
                    onClick={() => openRenameModal(avd)}
                    disabled={actionInFlight !== null || avd.running}
                    title={avd.running ? t('emulatorsStop') : undefined}
                  >
                    {t('emulatorsRename')}
                  </AppButton>
                  <AppButton
                    size="small"
                    danger
                    icon={<DeleteOutlined />}
                    // biome-ignore lint/performance/noJsxPropsBind: handler depends on loop variable avd
                    onClick={() => handleDelete(avd)}
                    loading={actionInFlight === deleteKey}
                    disabled={actionInFlight !== null || avd.running}
                  >
                    {t('emulatorsDelete')}
                  </AppButton>
                </Space>
              </div>
            </Card>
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
          style={{ marginTop: 8 }}
        />
      </Modal>

      <CreateEmulatorWizard
        t={t}
        open={createWizardOpen}
        // biome-ignore lint/performance/noJsxPropsBind: simple state setter
        onClose={() => setCreateWizardOpen(false)}
        // biome-ignore lint/performance/noJsxPropsBind: triggers refresh after create
        onSuccess={() => void fetchAvds()}
        showError={showError}
        showSuccess={showSuccess}
        showInfo={showInfo}
        existingNames={avds.map((a) => a.name)}
      />
    </CollapsibleSection>
  );
}
