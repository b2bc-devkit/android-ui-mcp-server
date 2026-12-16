/**
 * CreateEmulatorWizard — step-by-step modal for creating a new AVD.
 *
 * Steps:
 *   1. Select a system image (installed or downloadable)
 *   2. Select a device profile (pixel_6, pixel_7, etc.)
 *   3. Name the emulator
 *   4. Review + create
 *
 * If the selected system image is not yet installed, it is downloaded
 * automatically before proceeding to step 2.
 *
 * All state/IPC lives in {@link useCreateEmulator}; step markup lives in
 * {@link CreateWizardSteps}.
 */
import { Modal, Space, Steps, Typography } from 'antd';
import type React from 'react';
import { useMemo } from 'react';
import type { UiEventBus } from '../hooks/useUiEvents.js';
import {
  useCreateEmulator,
  type CreateEmulatorToasts,
} from '../hooks/useCreateEmulator.js';
import {
  StepDeviceProfile,
  StepName,
  StepReview,
  StepSystemImage,
} from './CreateWizardSteps.js';
import { Codicon, AppButton } from './ui/index.js';

const MARGIN_BOTTOM_24_STYLE: React.CSSProperties = { marginBottom: 24 };
const NAV_STYLE: React.CSSProperties = {
  marginTop: 24,
  display: 'flex',
  justifyContent: 'space-between',
};

/**
 * Props for the {@link CreateEmulatorWizard} component.
 */
export interface CreateEmulatorWizardProps extends CreateEmulatorToasts {
  /** Translation function for the active locale. */
  t: (key: string) => string;
  /** Whether the modal is open. */
  open: boolean;
  /** Called when the user closes the wizard. */
  onClose: () => void;
  /** Called after a successful create (refreshes the AVD list). */
  onSuccess: () => void;
  /** Names of existing AVDs — used to validate the new name. */
  existingNames: string[];
  /** UI event bus ref — used to subscribe to install progress events. */
  eventBusRef: React.RefObject<UiEventBus | null>;
}

/**
 * Renders the create-emulator wizard modal.
 *
 * @param props - The {@link CreateEmulatorWizardProps} for the component.
 * @returns The modal element.
 */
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
  const wizard = useCreateEmulator({
    t,
    open,
    onClose,
    onSuccess,
    showError,
    showSuccess,
    showInfo,
    existingNames,
    eventBusRef,
  });

  const {
    step,
    images,
    imagesLoading,
    imagesError,
    selectedImage,
    setSelectedImage,
    installing,
    installProgress,
    devices,
    devicesLoading,
    selectedDevice,
    setSelectedDevice,
    name,
    setName,
    creating,
    selectedImageObj,
    nameValid,
    nameExists,
    canCreate,
    handleNext,
    handleBack,
    handleCreate,
  } = wizard;

  const steps = useMemo(
    () =>
      [
        t('emulatorsCreateStep1Title'),
        t('emulatorsCreateStep2Title'),
        t('emulatorsCreateStep3Title'),
        t('emulatorsCreateStep4Title'),
      ].map((title, index) => ({
        title,
        icon:
          index < step ? (
            <Codicon name="check" />
          ) : (
            <span className="create-step-number">{index + 1}</span>
          ),
      })),
    [t, step],
  );

  const renderStep = () => {
    switch (step) {
      case 0:
        return (
          <StepSystemImage
            t={t}
            images={images}
            imagesLoading={imagesLoading}
            imagesError={imagesError}
            selectedImage={selectedImage}
            setSelectedImage={setSelectedImage}
            installing={installing}
            installProgress={installProgress}
          />
        );
      case 1:
        return (
          <StepDeviceProfile
            t={t}
            devices={devices}
            devicesLoading={devicesLoading}
            selectedDevice={selectedDevice}
            setSelectedDevice={setSelectedDevice}
          />
        );
      case 2:
        return (
          <StepName
            t={t}
            name={name}
            setName={setName}
            nameValid={nameValid}
            nameExists={nameExists}
          />
        );
      case 3:
        return (
          <StepReview
            t={t}
            selectedImageObj={selectedImageObj}
            selectedDevice={selectedDevice}
            name={name}
            creating={creating}
          />
        );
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
      closeIcon={<Codicon name="close" />}
    >
      <Typography.Paragraph type="secondary">
        {t('emulatorsCreateDescription')}
      </Typography.Paragraph>

      <Steps current={step} size="small" items={steps} style={MARGIN_BOTTOM_24_STYLE} />

      {renderStep()}

      {/* Navigation buttons */}
      <div style={NAV_STYLE}>
        <AppButton icon={<Codicon name="close" />} onClick={onClose} disabled={creating || installing}>
          {t('emulatorsCreateCancel')}
        </AppButton>
        <Space>
          {step > 0 && (
            <AppButton
              icon={<Codicon name="arrow-left" />}
              onClick={handleBack}
              disabled={creating || installing}
            >
              {t('emulatorsCreateBack')}
            </AppButton>
          )}
          {step < 3 && (
            <AppButton
              type="primary"
              icon={<Codicon name="arrow-right" />}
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
              icon={<Codicon name="check" />}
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
