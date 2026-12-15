import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import type { AppUpdateStatus } from '../types.js';
import { UpdateControl, type UpdateControlProps } from './UpdateControl.js';

const labels: Record<string, string> = {
  restartToUpdate: 'Restart to Update',
  updateCheckForUpdates: 'Check for updates',
  updateChecking: 'Checking for updates…',
  updateUpToDate: 'App is up to date — check again',
  updateInstalling: 'Downloading and installing update…',
  updateRetryCheck: 'Update check failed — retry',
  updateRetryInstall: 'Update installation failed — retry',
  updateCurrentVersion: 'Current version',
  updateAvailableVersion: 'Available version',
  updatePackageManager: 'Package manager',
  updateLastChecked: 'Last checked',
};
const t = (key: string) => labels[key] ?? key;
const noop = () => {};

function status(overrides: Partial<AppUpdateStatus>): AppUpdateStatus {
  return {
    phase: 'unchecked',
    currentVersion: '3.0.0',
    packageManager: 'homebrew',
    ...overrides,
  };
}

function render(
  props: Omit<UpdateControlProps, 't' | 'onCheck' | 'onInstall' | 'onRestart' | 'onUninstall'>,
): string {
  return renderToStaticMarkup(
    createElement(UpdateControl, {
      ...props,
      t,
      onCheck: noop,
      onInstall: noop,
      onRestart: noop,
      onUninstall: noop,
    }),
  );
}

describe('UpdateControl', () => {
  it('renders the prominent restart action when an update is ready', () => {
    const html = render({
      status: status({ phase: 'readyToRestart', availableVersion: '3.1.0' }),
    });

    expect(html).toContain('Restart to Update');
    expect(html).toContain('data-testid="restart-to-update"');
  });

  it('renders phase-specific compact actions', () => {
    for (const [phase, label] of [
      ['unchecked', 'Check for updates'],
      ['checking', 'Checking for updates…'],
      ['upToDate', 'App is up to date — check again'],
      ['installing', 'Downloading and installing update…'],
      ['error', 'Update check failed — retry'],
    ] as const) {
      const html = render({ status: status({ phase }) });
      expect(html).toContain(`aria-label="${label}"`);
      expect(html).toContain('data-testid="app-update-control"');
    }
  });

  it('uses install retry when an update version survived an install error', () => {
    const html = render({ status: status({ phase: 'error', availableVersion: '3.1.0' }) });

    expect(html).toContain('aria-label="Update installation failed — retry"');
  });

  it('is hidden while loading', () => {
    expect(render({ status: undefined })).toBe('');
  });

  it('renders the bare version label on unsupported installations', () => {
    const html = render({ status: status({ phase: 'unsupported' }) });

    expect(html).toContain('v3.0.0');
    expect(html).toContain('data-testid="app-update-control"');
    // No interactive update affordances without a package manager.
    expect(html).not.toContain('Check for updates');
  });
});
