/**
 * CreateEmulatorWizard — step-by-step wizard for creating a new AVD.
 *
 * Steps:
 *   1. Select a system image (installed or downloadable)
 *   2. Select a device profile (pixel_6, pixel_7, etc.)
 *   3. Name the emulator
 *   4. Review + create
 *
 * If the selected system image is not yet installed, it is downloaded
 * automatically before proceeding to step 2.
 */

import {
  ArrowLeftOutlined,
  ArrowRightOutlined,
  CheckCircleOutlined,
  CheckOutlined,
  CloseOutlined,
  DownloadOutlined,
} from '@ant-design/icons';
import {
  Alert,
  Card,
  Input,
  Modal,
  Select,
  Skeleton,
  Space,
  Spin,
  Steps,
  Table,
  type TableColumnsType,
  Tag,
  Typography,
} from 'antd';
import type React from 'react';
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { nativeClient } from '../nativeClient.js';
import { AppButton } from './AppButton.js';

const AVD_NAME_RE = /^[A-Za-z0-9._-]+$/;
const FIRST_WORD_RE = /^\S+/;

const FULL_WIDTH_STYLE: React.CSSProperties = { width: '100%' };
const MARGIN_TOP_8_STYLE: React.CSSProperties = { marginTop: 8 };
const MARGIN_TOP_12_STYLE: React.CSSProperties = { marginTop: 12 };
const MARGIN_BOTTOM_24_STYLE: React.CSSProperties = { marginBottom: 24 };
const NAME_HINT_STYLE: React.CSSProperties = {
  fontSize: 12,
  display: 'block',
  marginTop: 4,
};
const TABLE_SCROLL_Y: { y: string } = { y: '50vh' };
const SKELETON_AVATAR_CIRCLE: { size: 'small'; shape: 'circle' } = {
  size: 'small',
  shape: 'circle',
};
const SKELETON_TITLE_WIDTHS = { width: ['60%', '30%'] };

interface SystemImage {
  path: string;
  apiLevel: number;
  apiDisplay: string;
  label: string;
  installed: boolean;
}

export interface CreateEmulatorWizardProps {
  t: (key: string) => string;
  open: boolean;
  onClose: () => void;
  onSuccess: () => void;
  showError: (
    title: string,
    details?: string | Error | unknown,
    options?: { t?: (key: string) => string },
  ) => void;
  showSuccess: (title: string) => void;
  showInfo: (title: string) => void;
  existingNames: string[];
  /** UI event bus ref — used to subscribe to install progress events. */
  eventBusRef: React.RefObject<import('../hooks/useUiEvents.js').UiEventBus | null>;
}

export function CreateEmulatorWizard({
  t,
  open,
  onClose,
  onSuccess,
  showError,
  showSuccess,
  showInfo,
  existingNames,
  eventBusRef,
}: CreateEmulatorWizardProps): React.ReactElement {
  const [step, setStep] = useState(0);
  const [images, setImages] = useState<SystemImage[]>([]);
  const [imagesLoading, setImagesLoading] = useState(false);
  const [imagesError, setImagesError] = useState<string | null>(null);
  const [selectedImage, setSelectedImage] = useState<string | null>(null);
  const [installing, setInstalling] = useState(false);
  const [installProgress, setInstallProgress] = useState('');
  const mountedRef = useRef(true);
  useEffect(() => {
    console.debug('[CreateEmulatorWizard] effect: mount');
    mountedRef.current = true;
    return () => {
      console.debug('[CreateEmulatorWizard] effect: unmount');
      mountedRef.current = false;
    };
  }, []);

  // Subscribe to real-time install progress events from the backend.
  // The backend streams sdkmanager stdout/stderr line-by-line over the native
  // UI event channel so the user sees download progress (%, speed, ETA)
  // instead of a static "Installing..." message.
  useEffect(() => {
    console.debug('[CreateEmulatorWizard] effect: subscribing to install progress events');
    const eventBus = eventBusRef.current;
    if (!eventBus) return;

    const onProgress = (payload: { type: string; line?: string; error?: string }) => {
      if (!payload || !mountedRef.current) return;
      if (payload.type === 'progress' && payload.line) {
        setInstallProgress(payload.line);
      } else if (payload.type === 'error') {
        console.warn('[CreateEmulatorWizard] install progress error: ', payload.error);
        setInstallProgress(payload.error || t('emulatorsCreateImageInstallFail'));
      }
      // 'done' is handled by the fetch response in handleInstallImage
    };

    eventBus.on('image-install-progress', onProgress);
    return () => {
      console.debug('[CreateEmulatorWizard] effect: unsubscribing from install progress events');
      eventBus.off('image-install-progress', onProgress);
    };
  }, [eventBusRef, t]);

  const [devices, setDevices] = useState<string[]>([]);
  const [devicesLoading, setDevicesLoading] = useState(false);
  const [selectedDevice, setSelectedDevice] = useState('pixel_6');

  const [name, setName] = useState('');
  const [creating, setCreating] = useState(false);

  const fetchImages = useCallback(async () => {
    console.debug('[CreateEmulatorWizard] fetching system images');
    setImagesLoading(true);
    setImagesError(null);
    try {
      const data = await nativeClient.command<{
        success: boolean;
        images?: SystemImage[];
        error?: string;
      }>('emulators.images');
      if (!data.success) throw new Error(data.error || 'Failed');
      console.debug('[CreateEmulatorWizard] system images loaded: ', data.images?.length ?? 0);
      setImages(data.images || []);
    } catch (error: unknown) {
      console.error('[CreateEmulatorWizard] failed to load system images: ', error);
      const msg = (error as { message?: string })?.message || 'Failed to load system images';
      setImagesError(msg);
      setImages([]);
    } finally {
      setImagesLoading(false);
    }
  }, []);

  const fetchDevices = useCallback(async () => {
    console.debug('[CreateEmulatorWizard] fetching device profiles');
    setDevicesLoading(true);
    try {
      const data = await nativeClient.command<{
        success: boolean;
        devices?: string[];
        error?: string;
      }>('emulators.devices');
      if (!data.success) throw new Error(data.error || 'Failed');
      console.debug('[CreateEmulatorWizard] device profiles loaded: ', data.devices?.length ?? 0);
      setDevices(data.devices || ['pixel_6']);
    } catch (error: unknown) {
      console.error('[CreateEmulatorWizard] failed to load device profiles: ', error);
      setDevices(['pixel_6']);
    } finally {
      setDevicesLoading(false);
    }
  }, []);

  useEffect(() => {
    console.debug('[CreateEmulatorWizard] effect: open state changed', { open });
    if (open) {
      setStep(0);
      setSelectedImage(null);
      setSelectedDevice('pixel_6');
      setName('');
      setInstallProgress('');
      void fetchImages();
    }
  }, [open, fetchImages]);

  useEffect(() => {
    console.debug('[CreateEmulatorWizard] effect: step/devices check', { open, step, deviceCount: devices.length });
    if (open && step === 1 && devices.length === 0) {
      void fetchDevices();
    }
  }, [open, step, devices.length, fetchDevices]);

  const selectedImageObj = images.find((i) => i.path === selectedImage);
  const nameValid = name.trim().length > 0 && AVD_NAME_RE.test(name.trim());
  const nameExists = existingNames.includes(name.trim());
  const canCreate = selectedImage !== null && nameValid && !nameExists && !creating;

  const handleInstallImage = useCallback(async () => {
    if (!selectedImage) return;
    setInstalling(true);
    setInstallProgress(t('emulatorsCreateImageInstalling'));
    try {
      const data = await nativeClient.command<{ success: boolean; error?: string }>(
        'emulators.images.install',
        { imagePath: selectedImage },
      );
      if (!data.success) throw new Error(data.error || 'Failed');
      if (mountedRef.current) {
        showSuccess(t('emulatorsCreateImageInstallOk'));
        // Refresh images to mark as installed
        await fetchImages();
      }
    } catch (error: unknown) {
      if (mountedRef.current) showError(t('emulatorsCreateImageInstallFail'), error, { t });
    } finally {
      if (mountedRef.current) {
        setInstalling(false);
        setInstallProgress('');
      }
    }
  }, [selectedImage, fetchImages, showSuccess, showError, t]);

  const handleNext = useCallback(() => {
    if (step === 0 && selectedImageObj && !selectedImageObj.installed) {
      // Need to install first
      void handleInstallImage();
      return;
    }
    setStep((s) => Math.min(s + 1, 3));
  }, [step, selectedImageObj, handleInstallImage]);

  const handleBack = useCallback(() => {
    setStep((s) => Math.max(s - 1, 0));
  }, []);

  const handleCreate = useCallback(async () => {
    if (!canCreate) return;
    setCreating(true);
    showInfo(t('emulatorsCreateCreating'));
    try {
      const data = await nativeClient.command<{ success: boolean; error?: string }>(
        'emulators.create',
        {
          name: name.trim(),
          imagePath: selectedImage,
          device: selectedDevice,
        },
      );
      if (!data.success) throw new Error(data.error || 'Failed');
      if (mountedRef.current) {
        showSuccess(t('emulatorsCreateCreated'));
        onSuccess();
        onClose();
      }
    } catch (error: unknown) {
      if (mountedRef.current) showError(t('emulatorsCreateFailed'), error, { t });
    } finally {
      if (mountedRef.current) setCreating(false);
    }
  }, [
    canCreate,
    name,
    selectedImage,
    selectedDevice,
    showInfo,
    showSuccess,
    showError,
    onSuccess,
    onClose,
    t,
  ]);

  const steps = useMemo(
    () => [
      { title: t('emulatorsCreateStep1Title') },
      { title: t('emulatorsCreateStep2Title') },
      { title: t('emulatorsCreateStep3Title') },
      { title: t('emulatorsCreateStep4Title') },
    ],
    [t],
  );

  const onImageRowClick = useCallback(
    (record: SystemImage) => ({
      onClick: () => setSelectedImage(record.path),
    }),
    [],
  );

  const onRowSelectionChange = useCallback((keys: React.Key[]) => {
    setSelectedImage(keys[0] as string);
  }, []);

  const rowSelection = useMemo(
    () => ({
      type: 'radio' as const,
      selectedRowKeys: selectedImage ? [selectedImage] : [],
      onChange: onRowSelectionChange,
    }),
    [selectedImage, onRowSelectionChange],
  );

  const onNameChange = useCallback((e: React.ChangeEvent<HTMLInputElement>) => {
    setName(e.target.value);
  }, []);

  const deviceOptions = useMemo(
    () => devices.map((d) => ({ value: d, label: d })),
    [devices],
  );

  const imageColumns = useMemo<TableColumnsType<SystemImage>>(() => [
    {
      title: t('emulatorsCreateImageApiLevel'),
      dataIndex: 'apiDisplay',
      key: 'apiDisplay',
      width: 100,
      render: (text: string) => <Typography.Text strong>{text}</Typography.Text>,
    },
    {
      title: t('emulatorsCreateImageLabel'),
      dataIndex: 'label',
      key: 'label',
      ellipsis: true,
    },
    {
      title: (t('emulatorsCreateImageInstalled').match(FIRST_WORD_RE) ?? ['Status'])[0],
      dataIndex: 'installed',
      key: 'installed',
      width: 160,
      render: (installed: boolean) =>
        installed ? (
          <Tag color="success" icon={<CheckCircleOutlined />}>
            {t('emulatorsCreateImageInstalled')}
          </Tag>
        ) : (
          <Tag color="warning" icon={<DownloadOutlined />}>
            {t('emulatorsCreateImageDownload')}
          </Tag>
        ),
    },
  ], [t]);

  const renderStep1 = () => (
    <div>
      <Typography.Title level={5}>{t('emulatorsCreateStep1Title')}</Typography.Title>
      <Typography.Paragraph type="secondary">{t('emulatorsCreateStep1Desc')}</Typography.Paragraph>

      {Boolean(imagesLoading) && (
        <Space direction="vertical" style={FULL_WIDTH_STYLE} size={12}>
          {[0, 1, 2, 3].map((i) => (
            <Skeleton
              key={i}
              active
              avatar={SKELETON_AVATAR_CIRCLE}
              paragraph={false}
              title={SKELETON_TITLE_WIDTHS}
            />
          ))}
        </Space>
      )}
      {Boolean(imagesError) && <Alert type="error" message={imagesError ?? ''} showIcon />}
      {!imagesLoading && !imagesError && images.length === 0 && (
        <Typography.Text type="secondary">{t('emulatorsCreateImageNone')}</Typography.Text>
      )}

      {!imagesLoading && !imagesError && images.length > 0 && (
        <Table<SystemImage>
          columns={imageColumns}
          dataSource={images}
          rowKey="path"
          size="small"
          pagination={false}
          scroll={TABLE_SCROLL_Y}
          rowSelection={rowSelection}
          onRow={onImageRowClick}
        />
      )}

      {Boolean(installing) && (
        <Alert
          type="info"
          icon={<Spin size="small" />}
          showIcon
          style={MARGIN_TOP_12_STYLE}
          message={
            <div style={{ fontFamily: 'monospace', fontSize: 12, whiteSpace: 'pre-wrap' }}>
              {installProgress || t('emulatorsCreateImageInstalling')}
            </div>
          }
        />
      )}
    </div>
  );

  const renderStep2 = () => (
    <div>
      <Typography.Title level={5}>{t('emulatorsCreateStep2Title')}</Typography.Title>
      <Typography.Paragraph type="secondary">{t('emulatorsCreateStep2Desc')}</Typography.Paragraph>

      {Boolean(devicesLoading) && (
        <Skeleton.Input active size="default" style={FULL_WIDTH_STYLE} />
      )}
      {!devicesLoading && devices.length === 0 && (
        <Typography.Text type="secondary">{t('emulatorsCreateDeviceNone')}</Typography.Text>
      )}

      <Select
        value={selectedDevice}
        onChange={setSelectedDevice}
        style={FULL_WIDTH_STYLE}
        options={deviceOptions}
      />
    </div>
  );

  const renderStep3 = () => (
    <div>
      <Typography.Title level={5}>{t('emulatorsCreateStep3Title')}</Typography.Title>
      <Typography.Paragraph type="secondary">{t('emulatorsCreateStep3Desc')}</Typography.Paragraph>

      <Typography.Text>{t('emulatorsCreateNameLabel')}</Typography.Text>
      <Input
        value={name}
        onChange={onNameChange}
        placeholder={t('emulatorsCreateNamePlaceholder')}
        autoFocus
        style={MARGIN_TOP_8_STYLE}
        status={name.length > 0 && (!nameValid || nameExists) ? 'error' : undefined}
      />
      <Typography.Text type="secondary" style={NAME_HINT_STYLE}>
        {t('emulatorsCreateNameHint')}
      </Typography.Text>
      {Boolean(nameExists) && (
        <Alert
          type="error"
          message={t('emulatorsCreateNameExists')}
          showIcon
          style={MARGIN_TOP_8_STYLE}
        />
      )}
    </div>
  );

  const renderStep4 = () => (
    <div>
      <Typography.Title level={5}>{t('emulatorsCreateStep4Title')}</Typography.Title>
      <Typography.Paragraph type="secondary">{t('emulatorsCreateStep4Desc')}</Typography.Paragraph>

      <Card size="small" className="create-wizard-summary">
        <Space direction="vertical" style={FULL_WIDTH_STYLE}>
          <div>
            <Typography.Text type="secondary">{t('emulatorsCreateSummaryImage')}:</Typography.Text>{' '}
            <Typography.Text strong>
              {t('emulatorsCreateImageApiLevel')} {selectedImageObj?.apiDisplay} —{' '}
              {selectedImageObj?.label}
            </Typography.Text>
          </div>
          <div>
            <Typography.Text type="secondary">{t('emulatorsCreateSummaryDevice')}:</Typography.Text>{' '}
            <Typography.Text strong>{selectedDevice}</Typography.Text>
          </div>
          <div>
            <Typography.Text type="secondary">{t('emulatorsCreateSummaryName')}:</Typography.Text>{' '}
            <Typography.Text strong>{name.trim()}</Typography.Text>
          </div>
        </Space>
      </Card>

      {Boolean(creating) && (
        <Alert
          type="info"
          message={t('emulatorsCreateCreating')}
          icon={<Spin size="small" />}
          showIcon
          style={MARGIN_TOP_12_STYLE}
        />
      )}
    </div>
  );

  const renderStep = () => {
    switch (step) {
      case 0:
        return renderStep1();
      case 1:
        return renderStep2();
      case 2:
        return renderStep3();
      case 3:
        return renderStep4();
      default:
        return null;
    }
  };

  return (
    <Modal
      title={t('emulatorsCreateTitle')}
      open={open}
      onCancel={onClose}
      width={640}
      footer={null}
      destroyOnClose
    >
      <Typography.Paragraph type="secondary">
        {t('emulatorsCreateDescription')}
      </Typography.Paragraph>

      <Steps current={step} size="small" items={steps} style={MARGIN_BOTTOM_24_STYLE} />

      {renderStep()}

      {/* Navigation buttons */}
      <div style={{ marginTop: 24, display: 'flex', justifyContent: 'space-between' }}>
        <AppButton icon={<CloseOutlined />} onClick={onClose} disabled={creating || installing}>
          {t('emulatorsCreateCancel')}
        </AppButton>
        <Space>
          {step > 0 && (
            <AppButton
              icon={<ArrowLeftOutlined />}
              onClick={handleBack}
              disabled={creating || installing}
            >
              {t('emulatorsCreateBack')}
            </AppButton>
          )}
          {step < 3 && (
            <AppButton
              type="primary"
              icon={<ArrowRightOutlined />}
              onClick={handleNext}
              disabled={
                (step === 0 && !selectedImage) ||
                installing ||
                (step === 0 && selectedImageObj?.installed === false && installing)
              }
              loading={installing}
            >
              {step === 0 && selectedImageObj && !selectedImageObj.installed
                ? t('emulatorsCreateImageDownload')
                : t('emulatorsCreateNext')}
            </AppButton>
          )}
          {step === 3 && (
            <AppButton
              type="primary"
              icon={<CheckOutlined />}
              onClick={handleCreate}
              disabled={!canCreate}
              loading={creating}
            >
              {t('emulatorsCreateFinish')}
            </AppButton>
          )}
        </Space>
      </div>
    </Modal>
  );
}
