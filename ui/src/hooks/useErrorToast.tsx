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

import { InfoCircleOutlined } from '@ant-design/icons';
import { App } from 'antd';
import { useCallback, useRef } from 'react';
import { AppButton } from '../components/AppButton.js';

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
    <AppButton
      size="small"
      type="primary"
      danger
      icon={<InfoCircleOutlined />}
      onClick={handleClick}
    >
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
      title,
      width: 600,
      content: (
        <pre
          style={{
            margin: 0,
            padding: 12,
            background: 'rgba(0,0,0,0.25)',
            borderRadius: 6,
            fontSize: 12,
            lineHeight: 1.5,
            overflowX: 'auto',
            whiteSpace: 'pre-wrap',
            wordBreak: 'break-word',
            maxHeight: '60vh',
          }}
        >
          {detailsText}
        </pre>
      ),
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
        message: title,
        description: detailsText.length > 120 ? `${detailsText.slice(0, 120)}…` : detailsText,
        duration: 0,
        placement: 'bottomRight',
        btn: (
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
      message.success({ content: title, duration: 3 });
    },
    [message],
  );

  /** Displays an info toast. */
  const showInfo = useCallback(
    (title: string) => {
      message.info({ content: title, duration: 3 });
    },
    [message],
  );

  return { showError, showSuccess, showInfo };
}
