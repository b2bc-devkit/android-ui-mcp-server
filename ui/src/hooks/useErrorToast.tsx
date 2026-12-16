/**
 * `useErrorToast` — central error display system using Ant Design's
 * `notification` (toast with action button) + `modal` (details dialog).
 *
 * Provides a `showError` function that displays a toast notification
 * with a "Details" button. Clicking "Details" opens a modal dialog
 * with the full error message/stack trace.
 *
 * Requires the app to be wrapped in Ant Design's `<App>` component
 * (see `main.tsx`) so that `App.useApp()` can access the static
 * `notification` and `modal` instances.
 */
import { App } from 'antd';
import { useCallback, useRef } from 'react';
import { AppButton, Codicon } from '../components/ui/index.js';

type NotificationInstance = ReturnType<typeof App.useApp>['notification'];

interface DetailsButtonProps {
  title: string;
  detailsText: string;
  closeLabel: string;
  detailsLabel: string;
  openDetailsModal: (title: string, detailsText: string, closeLabel: string) => void;
  notification: NotificationInstance;
}

function DetailsButton({
  title,
  detailsText,
  closeLabel,
  detailsLabel,
  openDetailsModal,
  notification,
}: DetailsButtonProps): React.ReactElement {
  const handleClick = useCallback(() => {
    openDetailsModal(title, detailsText, closeLabel);
    notification.destroy();
  }, [openDetailsModal, title, detailsText, closeLabel, notification]);
  return (
    <AppButton size="small" icon={<Codicon name="info" />} onClick={handleClick}>
      {detailsLabel}
    </AppButton>
  );
}

/**
 * Options for {@link showError}.
 */
export interface ShowErrorOptions {
  /** Optional translation function for button labels. */
  t?: (key: string) => string;
  /**
   * Auto-close the toast after a few seconds instead of pinning it.
   * For errors the user can retry in place (wizard steps), a sticky toast
   * outlives its meaning: the retry succeeds and the stale error is still
   * on screen next to the success message — looking exactly like "it
   * errored, then paired anyway".
   */
  transient?: boolean;
  /**
   * antd notification key: a later notification with the same key replaces
   * this one instead of stacking, and {@link useErrorToast}'s
   * `dismissError(key)` can close it explicitly (e.g. when the operation
   * it complained about later succeeds).
   */
  key?: string;
}

/**
 * @returns An object with:
 *   - `showError(title, details?, options?)` — displays an error toast
 *     with a "Details" button that opens a modal with full error info.
 *   - `showSuccess(title)` — displays a success toast.
 *   - `showInfo(title)` — displays an info toast.
 */
export function useErrorToast() {
  const { message, modal, notification } = App.useApp();
  const modalInstanceRef = useRef<typeof modal>(modal);
  modalInstanceRef.current = modal;

  /**
   * Normalizes an error/details value into a displayable string.
   */
  const normalizeDetails = (details: string | Error | unknown): string => {
    if (details instanceof Error) {
      return details.stack || details.message;
    }
    if (typeof details === 'string') {
      return details;
    }
    if (details !== undefined && details !== null) {
      try {
        return JSON.stringify(details, null, 2);
      } catch {
        return String(details);
      }
    }
    return '';
  };

  /**
   * Opens a modal dialog with the full error details.
   */
  const openDetailsModal = useCallback((title: string, detailsText: string, closeLabel: string) => {
    modalInstanceRef.current.error({
      icon: <Codicon name="error" />,
      closeIcon: <Codicon name="close" />,
      title,
      width: 600,
      content: <pre className="error-details-pre">{detailsText}</pre>,
      okText: closeLabel,
      okButtonProps: { type: 'default' },
    });
  }, []);

  /**
   * Displays an error toast with a "Details" button.
   * Clicking "Details" opens a modal with the full error text.
   */
  // oxlint-disable-next-line react-hooks/exhaustive-deps
  const showError = useCallback(
    (title: string, details?: string | Error | unknown, options?: ShowErrorOptions) => {
      console.error('[useErrorToast] showError:', title, details);
      const t = options?.t;
      const detailsLabel = t ? t('details') : 'Details';
      const closeLabel = t ? t('close') : 'Close';

      const detailsText = details !== undefined ? normalizeDetails(details) : title;

      notification.error({
        icon: <Codicon name="error" />,
        closeIcon: <Codicon name="close" />,
        title,
        description: detailsText.length > 120 ? `${detailsText.slice(0, 120)}…` : detailsText,
        duration: options?.transient ? 6 : 0,
        key: options?.key,
        placement: 'bottomRight',
        actions: (
          <DetailsButton
            title={title}
            detailsText={detailsText}
            closeLabel={closeLabel}
            detailsLabel={detailsLabel}
            openDetailsModal={openDetailsModal}
            notification={notification}
          />
        ),
      });
    },
    [notification, openDetailsModal],
  );

  /** Displays a success toast. */
  const showSuccess = useCallback(
    (title: string) => {
      message.success({ content: title, icon: <Codicon name="pass" />, duration: 3 });
    },
    [message],
  );

  /** Displays an info toast. */
  const showInfo = useCallback(
    (title: string) => {
      message.info({ content: title, icon: <Codicon name="info" />, duration: 3 });
    },
    [message],
  );

  /**
   * Closes a keyed error notification — used when the operation it
   * complained about later succeeds, so a resolved problem never lingers
   * on screen next to the success message.
   */
  const dismissError = useCallback(
    (key: string) => {
      notification.destroy(key);
    },
    [notification],
  );

  return { showError, showSuccess, showInfo, dismissError };
}
