/**
 * `useCreateEmulator` — state + IPC for the "Create Emulator" wizard.
 *
 * Owns the 4-step flow state (system image → device profile → name →
 * review), the `emulators.images` / `emulators.devices` fetches, the
 * `emulators.images.install` download with live progress events, and the
 * final `emulators.create` call.
 */

import type React from 'react';
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { nativeClient } from '../nativeClient.js';
import { debugLog } from '../utils/debugLog.js';
import type { UiEventBus } from './useUiEvents.js';

const AVD_NAME_RE = /^[A-Za-z0-9._-]+$/;

/** A selectable Android system image. */
export interface SystemImage {
  path: string;
  apiLevel: number;
  apiDisplay: string;
  label: string;
  installed: boolean;
}

/** Toast callbacks passed down from the app root. */
export interface CreateEmulatorToasts {
  showError: (
    title: string,
    details?: string | Error | unknown,
    options?: { t?: (key: string) => string },
  ) => void;
  showSuccess: (title: string) => void;
  showInfo: (title: string) => void;
}

/**
 * Props for the {@link useCreateEmulator} hook.
 */
export interface UseCreateEmulatorArgs extends CreateEmulatorToasts {
  /** Translation function for the active locale. */
  t: (key: string) => string;
  /** Whether the wizard modal is open. */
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
 * Return value of {@link useCreateEmulator}.
 */
export interface CreateEmulatorState {
  /** Current wizard step index (0–3). */
  step: number;
  /** Available system images. */
  images: SystemImage[];
  imagesLoading: boolean;
  imagesError: string | null;
  /** Selected system image path. */
  selectedImage: string | null;
  setSelectedImage: (path: string | null) => void;
  /** Whether an image install is in flight. */
  installing: boolean;
  /** Last streamed install progress line. */
  installProgress: string;
  /** Available device profiles (e.g. `pixel_6`). */
  devices: string[];
  devicesLoading: boolean;
  /** Selected device profile. */
  selectedDevice: string;
  setSelectedDevice: (device: string) => void;
  /** New AVD name input value. */
  name: string;
  setName: (name: string) => void;
  /** Whether the create request is in flight. */
  creating: boolean;
  /** The selected image object, if any. */
  selectedImageObj: SystemImage | undefined;
  /** Whether the current name is syntactically valid. */
  nameValid: boolean;
  /** Whether the name collides with an existing AVD. */
  nameExists: boolean;
  /** Whether the final Create button is enabled. */
  canCreate: boolean;
  /** Advance to the next step (installing the image first when needed). */
  handleNext: () => void;
  /** Go back one step. */
  handleBack: () => void;
  /** Run `emulators.create` and close the wizard on success. */
  handleCreate: () => Promise<void>;
}

interface CommandResult {
  success: boolean;
  error?: string;
}

/**
 * Hook implementing the create-emulator wizard flow.
 *
 * @param args - The {@link UseCreateEmulatorArgs} for the hook.
 * @returns The {@link CreateEmulatorState} bundle.
 */
export function useCreateEmulator({
  t,
  open,
  onClose,
  onSuccess,
  showError,
  showSuccess,
  showInfo,
  existingNames,
  eventBusRef,
}: UseCreateEmulatorArgs): CreateEmulatorState {
  const [step, setStep] = useState(0);
  const [images, setImages] = useState<SystemImage[]>([]);
  const [imagesLoading, setImagesLoading] = useState(false);
  const [imagesError, setImagesError] = useState<string | null>(null);
  const [selectedImage, setSelectedImage] = useState<string | null>(null);
  const [installing, setInstalling] = useState(false);
  const [installProgress, setInstallProgress] = useState('');
  const [devices, setDevices] = useState<string[]>([]);
  const [devicesLoading, setDevicesLoading] = useState(false);
  const [selectedDevice, setSelectedDevice] = useState('pixel_6');
  const [name, setName] = useState('');
  const [creating, setCreating] = useState(false);

  const mountedRef = useRef(true);
  useEffect(() => {
    debugLog('[useCreateEmulator] effect: mount');
    mountedRef.current = true;
    return () => {
      debugLog('[useCreateEmulator] effect: unmount');
      mountedRef.current = false;
    };
  }, []);

  // Subscribe to real-time install progress events from the backend.
  // The backend streams sdkmanager stdout/stderr line-by-line over the native
  // UI event channel so the user sees download progress (%, speed, ETA)
  // instead of a static "Installing..." message.
  useEffect(() => {
    debugLog('[useCreateEmulator] effect: subscribing to install progress events');
    const eventBus = eventBusRef.current;
    if (!eventBus) return;

    const onProgress = (payload: { type: string; line?: string; error?: string }) => {
      if (!payload || !mountedRef.current) return;
      if (payload.type === 'progress' && payload.line) {
        setInstallProgress(payload.line);
      } else if (payload.type === 'error') {
        console.warn('[useCreateEmulator] install progress error: ', payload.error);
        setInstallProgress(payload.error || t('emulatorsCreateImageInstallFail'));
      }
      // 'done' is handled by the fetch response in handleInstallImage
    };

    eventBus.on('image-install-progress', onProgress);
    return () => {
      debugLog('[useCreateEmulator] effect: unsubscribing from install progress events');
      eventBus.off('image-install-progress', onProgress);
    };
  }, [eventBusRef, t]);

  const fetchImages = useCallback(async () => {
    debugLog('[useCreateEmulator] fetching system images');
    setImagesLoading(true);
    setImagesError(null);
    try {
      const data = await nativeClient.command<CommandResult & { images?: SystemImage[] }>(
        'emulators.images',
      );
      if (!data.success) throw new Error(data.error || 'Failed');
      debugLog('[useCreateEmulator] system images loaded: ', data.images?.length ?? 0);
      setImages(data.images || []);
    } catch (error: unknown) {
      console.error('[useCreateEmulator] failed to load system images: ', error);
      const msg = (error as { message?: string })?.message || 'Failed to load system images';
      setImagesError(msg);
      setImages([]);
    } finally {
      setImagesLoading(false);
    }
  }, []);

  const fetchDevices = useCallback(async () => {
    debugLog('[useCreateEmulator] fetching device profiles');
    setDevicesLoading(true);
    try {
      const data = await nativeClient.command<CommandResult & { devices?: string[] }>(
        'emulators.devices',
      );
      if (!data.success) throw new Error(data.error || 'Failed');
      debugLog('[useCreateEmulator] device profiles loaded: ', data.devices?.length ?? 0);
      setDevices(data.devices || ['pixel_6']);
    } catch (error: unknown) {
      console.error('[useCreateEmulator] failed to load device profiles: ', error);
      setDevices(['pixel_6']);
    } finally {
      setDevicesLoading(false);
    }
  }, []);

  useEffect(() => {
    debugLog('[useCreateEmulator] effect: open state changed', { open });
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
    debugLog('[useCreateEmulator] effect: step/devices check', {
      open,
      step,
      deviceCount: devices.length,
    });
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
      const data = await nativeClient.command<CommandResult>('emulators.images.install', {
        imagePath: selectedImage,
      });
      if (!data.success) throw new Error(data.error || 'Failed');
      if (mountedRef.current) {
        showSuccess(t('emulatorsCreateImageInstallOk'));
        // sdkmanager already confirmed the install — mark the image installed
        // locally and advance. A full `sdkmanager --list` refresh can take
        // over a minute, so it runs in the background.
        setImages((prev) =>
          prev.map((img) => (img.path === selectedImage ? { ...img, installed: true } : img)),
        );
        setStep(1);
        void fetchImages();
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
      const data = await nativeClient.command<CommandResult>('emulators.create', {
        name: name.trim(),
        imagePath: selectedImage,
        device: selectedDevice,
      });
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

  return useMemo(
    () => ({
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
    }),
    [
      step,
      images,
      imagesLoading,
      imagesError,
      selectedImage,
      installing,
      installProgress,
      devices,
      devicesLoading,
      selectedDevice,
      name,
      creating,
      selectedImageObj,
      nameValid,
      nameExists,
      canCreate,
      handleNext,
      handleBack,
      handleCreate,
    ],
  );
}
