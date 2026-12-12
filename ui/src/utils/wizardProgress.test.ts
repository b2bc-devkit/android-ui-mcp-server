import { describe, expect, it } from 'vitest';
import type { WizardProgress } from '../types.js';
import {
  connectFailureRevealsManualStep,
  freshestWizardProgress,
  wizardIssueForProgress,
} from './wizardProgress.js';

function progress(overrides: Partial<WizardProgress>): WizardProgress {
  return {
    attempt: 7,
    stage: 'failed',
    retryable: true,
    updatedAtMs: 1234,
    sequence: 10,
    ...overrides,
  };
}

describe('freshestWizardProgress', () => {
  it('keeps the higher attempt even when the incoming snapshot is stale', () => {
    const current = progress({ attempt: 3, sequence: 4 });
    const incoming = progress({ attempt: 2, sequence: 99 });
    expect(freshestWizardProgress(current, incoming)).toBe(current);
  });

  it('uses the tie-free transition sequence inside one attempt', () => {
    const current = progress({ sequence: 12, stage: 'verifying-online' });
    const incoming = progress({ sequence: 11, stage: 'connecting' });
    expect(freshestWizardProgress(current, incoming)).toBe(current);
    expect(freshestWizardProgress(incoming, current)).toBe(current);
  });

  it('accepts a newer attempt from bootstrap/reset', () => {
    const current = progress({ attempt: 3, sequence: 12 });
    const incoming = progress({ attempt: 4, sequence: 13, stage: 'idle' });
    expect(freshestWizardProgress(current, incoming)).toBe(incoming);
  });
});

describe('connectFailureRevealsManualStep', () => {
  it('reveals the form after a terminal auto-connect failure', () => {
    for (const failureKind of [
      'connect-failed',
      'connect-verification-failed',
    ] as const) {
      expect(connectFailureRevealsManualStep(progress({ failureKind }))).toBe(
        true,
      );
    }
  });

  it('does not reveal the form for discovery, pairing, or non-terminal states', () => {
    expect(
      connectFailureRevealsManualStep(
        progress({ failureKind: 'connect-discovery-timeout' }),
      ),
    ).toBe(false);
    expect(
      connectFailureRevealsManualStep(
        progress({ failureKind: 'wrong-pairing-code-or-dropped' }),
      ),
    ).toBe(false);
    expect(
      connectFailureRevealsManualStep(
        progress({ stage: 'connecting', failureKind: 'connect-failed' }),
      ),
    ).toBe(false);
  });
});

describe('wizardIssueForProgress', () => {
  it('returns null without a failure kind', () => {
    expect(
      wizardIssueForProgress(progress({ failureKind: undefined })),
    ).toBeNull();
  });

  it('classifies wrong pairing codes as retryable pairing errors', () => {
    const issue = wizardIssueForProgress(
      progress({ failureKind: 'wrong-pairing-code-or-dropped' }),
    );
    expect(issue).toMatchObject({
      step: 'pairing',
      severity: 'error',
      retryable: true,
      titleKey: 'wizardFailureWrongPairingCodeTitle',
      actionKey: 'wizardFailureWrongPairingCodeAction',
      key: '7:10:wrong-pairing-code-or-dropped',
    });
  });

  it('classifies connect failures in the connect step', () => {
    const issue = wizardIssueForProgress(
      progress({ failureKind: 'connect-failed' }),
    );
    expect(issue).toMatchObject({
      step: 'connect',
      severity: 'error',
      retryable: true,
      titleKey: 'wizardFailureConnectFailedTitle',
    });
  });

  it('uses QR-specific recovery copy for QR pairing failures', () => {
    const dropped = wizardIssueForProgress(
      progress({ method: 'qr', failureKind: 'wrong-pairing-code-or-dropped' }),
    );
    expect(dropped?.actionKey).toBe('wizardFailureQrPairingDroppedAction');

    const discovery = wizardIssueForProgress(
      progress({ method: 'qr', failureKind: 'pairing-discovery-timeout' }),
    );
    expect(discovery?.actionKey).toBe('wizardFailureQrDiscoveryTimeoutAction');

    const manual = wizardIssueForProgress(
      progress({ method: 'manual', failureKind: 'pairing-discovery-timeout' }),
    );
    expect(manual?.actionKey).toBe(
      'wizardFailurePairingDiscoveryTimeoutAction',
    );
  });

  it('treats non-terminal failures as warnings and trusts the backend retry policy', () => {
    const automaticRetry = wizardIssueForProgress(
      progress({
        stage: 'pairing',
        failureKind: 'wrong-pairing-code-or-dropped',
        retryable: false,
      }),
    );
    expect(automaticRetry).toMatchObject({
      severity: 'warning',
      retryable: false,
    });

    const discoveryCanBeRestarted = wizardIssueForProgress(
      progress({
        stage: 'discovering-pairing',
        failureKind: 'pairing-discovery-timeout',
        retryable: true,
      }),
    );
    expect(discoveryCanBeRestarted).toMatchObject({
      severity: 'warning',
      retryable: true,
    });
  });

  it('assigns unknown failures after pairing to the connect step', () => {
    const issue = wizardIssueForProgress(
      progress({
        stage: 'connecting',
        failureKind: 'unknown',
        failureDetail: 'wire detail',
      }),
    );
    expect(issue).toMatchObject({ step: 'connect', detail: 'wire detail' });
  });
});
