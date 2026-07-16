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
  Radio,
  Select,
  Space,
  Spin,
  Steps,
  Tag,
  Typography,
} from 'antd';
import type React from 'react';
import { useCallback, useEffect, useRef, useState } from 'react';
import { AppButton } from './AppButton.js';

const AVD_NAME_RE = /^[A-Za-z0-9._-]+$/;

interface SystemImage {
  path: string;
  apiLevel: number;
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
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
    };
  }, []);

  const [devices, setDevices] = useState<string[]>([]);
  const [devicesLoading, setDevicesLoading] = useState(false);
  const [selectedDevice, setSelectedDevice] = useState('pixel_6');

  const [name, setName] = useState('');
  const [creating, setCreating] = useState(false);

  const fetchImages = useCallback(async () => {
    setImagesLoading(true);
    setImagesError(null);
    try {
      const res = await fetch('/emulators/images', { cache: 'no-store' });
      const data = (await res.json()) as {
        success: boolean;
        images?: SystemImage[];
        error?: string;
      };
      if (!data.success) throw new Error(data.error || 'Failed');
      setImages(data.images || []);
    } catch (error: unknown) {
      const msg = (error as { message?: string })?.message || 'Failed to load system images';
      setImagesError(msg);
      setImages([]);
    } finally {
      setImagesLoading(false);
    }
  }, []);

  const fetchDevices = useCallback(async () => {
    setDevicesLoading(true);
    try {
      const res = await fetch('/emulators/devices', { cache: 'no-store' });
      const data = (await res.json()) as { success: boolean; devices?: string[]; error?: string };
      if (!data.success) throw new Error(data.error || 'Failed');
      setDevices(data.devices || ['pixel_6']);
    } catch {
      setDevices(['pixel_6']);
    } finally {
      setDevicesLoading(false);
    }
  }, []);

  useEffect(() => {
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
      const res = await fetch('/emulators/images/install', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ imagePath: selectedImage }),
      });
      const data = (await res.json()) as { success: boolean; error?: string };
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
      const res = await fetch('/emulators', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          name: name.trim(),
          imagePath: selectedImage,
          device: selectedDevice,
        }),
      });
      const data = (await res.json()) as { success: boolean; error?: string };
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

  const steps = [
    { title: t('emulatorsCreateStep1Title') },
    { title: t('emulatorsCreateStep2Title') },
    { title: t('emulatorsCreateStep3Title') },
    { title: t('emulatorsCreateStep4Title') },
  ];

  const renderStep1 = () => (
    <div>
      <Typography.Title level={5}>{t('emulatorsCreateStep1Title')}</Typography.Title>
      <Typography.Paragraph type="secondary">{t('emulatorsCreateStep1Desc')}</Typography.Paragraph>

      {Boolean(imagesLoading) && <Spin tip={t('emulatorsCreateImageLoading')} />}
      {Boolean(imagesError) && <Alert type="error" message={imagesError ?? ''} showIcon />}
      {!imagesLoading && !imagesError && images.length === 0 && (
        <Typography.Text type="secondary">{t('emulatorsCreateImageNone')}</Typography.Text>
      )}

      <Radio.Group
        value={selectedImage}
        // biome-ignore lint/performance/noJsxPropsBind: simple state setter
        onChange={(e) => setSelectedImage(e.target.value)}
        className="create-wizard-image-list"
      >
        <Space direction="vertical" style={{ width: '100%' }}>
          {images.map((img) => (
            <Radio key={img.path} value={img.path} className="create-wizard-image-radio">
              <Space>
                <Typography.Text strong>
                  {t('emulatorsCreateImageApiLevel')} {img.apiLevel}
                </Typography.Text>
                <Typography.Text type="secondary">{img.label}</Typography.Text>
                <Tag color={img.installed ? 'success' : 'warning'}>
                  {img.installed ? (
                    <>
                      <CheckCircleOutlined /> {t('emulatorsCreateImageInstalled')}
                    </>
                  ) : (
                    <>
                      <DownloadOutlined /> {t('emulatorsCreateImageDownload')}
                    </>
                  )}
                </Tag>
              </Space>
            </Radio>
          ))}
        </Space>
      </Radio.Group>

      {Boolean(installing) && (
        <Alert
          type="info"
          message={installProgress}
          icon={<Spin size="small" />}
          showIcon
          style={{ marginTop: 12 }}
        />
      )}
    </div>
  );

  const renderStep2 = () => (
    <div>
      <Typography.Title level={5}>{t('emulatorsCreateStep2Title')}</Typography.Title>
      <Typography.Paragraph type="secondary">{t('emulatorsCreateStep2Desc')}</Typography.Paragraph>

      {Boolean(devicesLoading) && <Spin tip={t('emulatorsCreateDeviceLoading')} />}
      {!devicesLoading && devices.length === 0 && (
        <Typography.Text type="secondary">{t('emulatorsCreateDeviceNone')}</Typography.Text>
      )}

      <Select
        value={selectedDevice}
        onChange={setSelectedDevice}
        style={{ width: '100%' }}
        options={devices.map((d) => ({ value: d, label: d }))}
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
        // biome-ignore lint/performance/noJsxPropsBind: simple state setter
        onChange={(e) => setName(e.target.value)}
        placeholder={t('emulatorsCreateNamePlaceholder')}
        autoFocus
        style={{ marginTop: 8 }}
        status={name.length > 0 && (!nameValid || nameExists) ? 'error' : undefined}
      />
      <Typography.Text type="secondary" style={{ fontSize: 12, display: 'block', marginTop: 4 }}>
        {t('emulatorsCreateNameHint')}
      </Typography.Text>
      {Boolean(nameExists) && (
        <Alert
          type="error"
          message={t('emulatorsCreateNameExists')}
          showIcon
          style={{ marginTop: 8 }}
        />
      )}
    </div>
  );

  const renderStep4 = () => (
    <div>
      <Typography.Title level={5}>{t('emulatorsCreateStep4Title')}</Typography.Title>
      <Typography.Paragraph type="secondary">{t('emulatorsCreateStep4Desc')}</Typography.Paragraph>

      <Card size="small" className="create-wizard-summary">
        <Space direction="vertical" style={{ width: '100%' }}>
          <div>
            <Typography.Text type="secondary">{t('emulatorsCreateSummaryImage')}:</Typography.Text>{' '}
            <Typography.Text strong>
              {t('emulatorsCreateImageApiLevel')} {selectedImageObj?.apiLevel} —{' '}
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
          style={{ marginTop: 12 }}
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

      <Steps current={step} size="small" items={steps} style={{ marginBottom: 24 }} />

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
