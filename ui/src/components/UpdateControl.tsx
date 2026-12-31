/**
 * `UpdateControl` — compact Devin-style updater affordance for the top bar.
 *
 * Ordinary states are a small icon with a details popover. Once the update
 * transport (Homebrew on macOS, Scoop on Windows) has staged an update, the
 * control becomes the prominent `Restart to Update` button.
 */
import { Modal, Popover, Typography } from 'antd';
import type React from 'react';
import { useCallback, useState } from 'react';
import type { AppUpdateStatus } from '../types.js';
import { AppButton, Codicon } from './ui/index.js';

const UNINSTALL_OK_BUTTON_PROPS = { danger: true } as const;

/** Props for {@link UpdateControl}. */
export interface UpdateControlProps {
  /** Translation function for the active locale. */
  t: (key: string) => string;
  /** Latest updater status (`undefined` while first loading). */
  status: AppUpdateStatus | undefined;
  /** Start a check (which also downloads/installs automatically). */
  onCheck: () => void;
  /** Retry installation of an already discovered update. */
  onInstall: () => void;
  /** Restart into the installed update. */
  onRestart: () => void;
  /** Quit the app and remove the package-manager installation entirely. */
  onUninstall: () => void;
}

/**
 * Renders the update status/action control.
 *
 * @param props - The {@link UpdateControlProps} for the component.
 * @returns The updater control, the bare version label on unsupported
 * installations, or `null` while the status is still loading.
 */
export function UpdateControl({
  t,
  status,
  onCheck,
  onInstall,
  onRestart,
  onUninstall,
}: UpdateControlProps): React.ReactElement | null {
  const [uninstallConfirmOpen, setUninstallConfirmOpen] = useState(false);
  const openUninstallConfirm = useCallback(() => setUninstallConfirmOpen(true), []);
  const closeUninstallConfirm = useCallback(() => setUninstallConfirmOpen(false), []);
  const confirmUninstall = useCallback(() => {
    setUninstallConfirmOpen(false);
    onUninstall();
  }, [onUninstall]);

  if (!status) return null;

  // Unsupported installations (dev builds, no package manager) still show
  // the bare version label — the version is permanent status-bar telemetry,
  // only the update affordances are conditional.
  if (status.phase === 'unsupported') {
    return (
      <span className="update-control-version" data-testid="app-update-control">
        v{status.currentVersion}
      </span>
    );
  }

  if (status.phase === 'readyToRestart') {
    return (
      <AppButton
        type="primary"
        size="small"
        icon={<Codicon name="debug-restart" />}
        onClick={onRestart}
        testId="restart-to-update"
      >
        {t('restartToUpdate')}
      </AppButton>
    );
  }

  let icon = 'cloud-download';
  let title = t('updateCheckForUpdates');
  let loading = false;
  let onClick = onCheck;

  if (status.phase === 'checking') {
    icon = 'sync';
    title = t('updateChecking');
    loading = true;
  } else if (status.phase === 'upToDate') {
    icon = 'check';
    title = t('updateUpToDate');
  } else if (status.phase === 'installing') {
    icon = 'sync';
    title = t('updateInstalling');
    loading = true;
  } else if (status.phase === 'error') {
    icon = 'warning';
    title = status.availableVersion ? t('updateRetryInstall') : t('updateRetryCheck');
    onClick = status.availableVersion ? onInstall : onCheck;
  }

  const checkedAt = status.checkedAtMs ? new Date(status.checkedAtMs) : null;

  return (
    <>
      <Popover
        trigger="hover"
        placement="bottomRight"
        title={title}
        content={
          <div className="update-details">
            <table className="details-table update-details-table">
              <tbody>
                <tr>
                  <td className="details-table-dim">{t('updateCurrentVersion')}</td>
                  <td className="details-table-wrap">{status.currentVersion}</td>
                </tr>
                {status.availableVersion ? (
                  <tr>
                    <td className="details-table-dim">{t('updateAvailableVersion')}</td>
                    <td className="details-table-wrap">{status.availableVersion}</td>
                  </tr>
                ) : null}
                {status.packageManager ? (
                  <tr>
                    <td className="details-table-dim">{t('updatePackageManager')}</td>
                    <td className="details-table-wrap">{status.packageManager}</td>
                  </tr>
                ) : null}
                {checkedAt ? (
                  <tr>
                    <td className="details-table-dim">{t('updateLastChecked')}</td>
                    <td className="details-table-wrap">{checkedAt.toLocaleString()}</td>
                  </tr>
                ) : null}
              </tbody>
            </table>
            {status.message ? (
              <Typography.Paragraph type="danger" className="update-details-message">
                {status.message}
              </Typography.Paragraph>
            ) : null}
            <div className="update-details-actions">
              <AppButton
                size="small"
                type="text"
                icon={<Codicon name="sync" />}
                onClick={onCheck}
                loading={status.phase === 'checking'}
                disabled={loading}
                testId="app-update-check-now"
              >
                {t('updateCheckNow')}
              </AppButton>
              <AppButton
                size="small"
                danger
                type="text"
                icon={<Codicon name="trash" />}
                onClick={openUninstallConfirm}
                testId="app-uninstall-button"
              >
                {t('updateUninstall')}
              </AppButton>
            </div>
          </div>
        }
      >
        <span className="update-control-trigger">
          <AppButton
            size="small"
            icon={<Codicon name={icon} />}
            onClick={onClick}
            title={title}
            aria-label={title}
            loading={loading}
            disabled={loading}
            testId="app-update-control"
          >
            {`v${status.currentVersion}`}
          </AppButton>
        </span>
      </Popover>
      <Modal
        title={t('updateUninstallConfirmTitle')}
        open={uninstallConfirmOpen}
        onOk={confirmUninstall}
        onCancel={closeUninstallConfirm}
        okText={t('updateUninstallConfirmOk')}
        cancelText={t('updateUninstallConfirmCancel')}
        okButtonProps={UNINSTALL_OK_BUTTON_PROPS}
        closeIcon={<Codicon name="close" />}
      >
        <Typography.Paragraph>{t('updateUninstallConfirmDescription')}</Typography.Paragraph>
      </Modal>
    </>
  );
}
