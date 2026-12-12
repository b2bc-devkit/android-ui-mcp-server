/**
 * Presentation helpers for the structured wireless-pairing state machine.
 *
 * The backend owns the authoritative state in `WizardProgress`; this module
 * only classifies a terminal/advisory failure into the wizard step that must
 * display it and into stable translation keys. Keeping the mapping pure makes
 * the pairing matrix testable without rendering React.
 */

import type { WizardFailureKind, WizardProgress } from '../types.js';

/** Wizard area responsible for resolving a failure. */
export type WizardIssueStep = 'pairing' | 'connect';

/** User-facing classification of one structured wizard failure. */
export interface WizardIssue {
  /** Backend failure kind, retained for retry-policy decisions. */
  kind: WizardFailureKind;
  /** Step/card where the issue belongs. */
  step: WizardIssueStep;
  /** Translation key for a short failure title. */
  titleKey: string;
  /** Translation key for an actionable recovery instruction. */
  actionKey: string;
  /** Advisory failures are warnings; terminal failures are errors. */
  severity: 'warning' | 'error';
  /** Whether the current user action can be retried meaningfully now. */
  retryable: boolean;
  /** Stable identity of this backend failure transition. */
  key: string;
  /** Raw backend detail for the unknown/diagnostic fallback. */
  detail?: string;
}

interface FailureCopyKeys {
  step: WizardIssueStep;
  titleKey: string;
  actionKey: string;
}

const FAILURE_COPY: Record<WizardFailureKind, FailureCopyKeys> = {
  'wrong-pairing-code-or-dropped': {
    step: 'pairing',
    titleKey: 'wizardFailureWrongPairingCodeTitle',
    actionKey: 'wizardFailureWrongPairingCodeAction',
  },
  'pairing-endpoint-unreachable': {
    step: 'pairing',
    titleKey: 'wizardFailurePairingEndpointUnreachableTitle',
    actionKey: 'wizardFailurePairingEndpointUnreachableAction',
  },
  'adb-server-fault': {
    step: 'pairing',
    titleKey: 'wizardFailureAdbServerFaultTitle',
    actionKey: 'wizardFailureAdbServerFaultAction',
  },
  'pairing-discovery-timeout': {
    step: 'pairing',
    titleKey: 'wizardFailurePairingDiscoveryTimeoutTitle',
    actionKey: 'wizardFailurePairingDiscoveryTimeoutAction',
  },
  'connect-discovery-timeout': {
    step: 'connect',
    titleKey: 'wizardFailureConnectDiscoveryTimeoutTitle',
    actionKey: 'wizardFailureConnectDiscoveryTimeoutAction',
  },
  'connect-failed': {
    step: 'connect',
    titleKey: 'wizardFailureConnectFailedTitle',
    actionKey: 'wizardFailureConnectFailedAction',
  },
  'connect-verification-failed': {
    step: 'connect',
    titleKey: 'wizardFailureConnectVerificationTitle',
    actionKey: 'wizardFailureConnectVerificationAction',
  },
  unknown: {
    step: 'pairing',
    titleKey: 'wizardFailureUnknownTitle',
    actionKey: 'wizardFailureUnknownAction',
  },
};

const CONNECT_STAGES = new Set([
  'resolving-connect',
  'connecting',
  'verifying-online',
]);

/**
 * Choose the newer of two wizard-progress states.
 *
 * Snapshot/bootstrap payloads can be assembled concurrently with a streamed
 * `wizardProgress` event. The backend transition sequence is monotonic and
 * tie-free, so it — not the event arrival order — decides which embedded
 * state is authoritative.
 */
export function freshestWizardProgress(
  current: WizardProgress,
  incoming: WizardProgress,
): WizardProgress {
  if (incoming.attempt !== current.attempt) {
    return incoming.attempt > current.attempt ? incoming : current;
  }
  return incoming.sequence >= current.sequence ? incoming : current;
}

/**
 * Whether a terminal connect failure must re-open the endpoint form even
 * though an auto-discovered address is present.
 *
 * The backend hides the manual form while a suggested endpoint exists (the
 * wizard auto-submits it). If that automatic connect fails, hiding the form
 * would strand the user with no way to correct or retry the endpoint.
 */
export function connectFailureRevealsManualStep(
  progress: WizardProgress,
): boolean {
  return (
    progress.stage === 'failed' &&
    (progress.failureKind === 'connect-failed' ||
      progress.failureKind === 'connect-verification-failed')
  );
}

/**
 * Convert structured backend progress into the issue shown in a wizard card.
 *
 * Returns `null` when no failure is active. `unknown` is assigned to the
 * connect step when the state machine was already past pairing; otherwise it
 * is treated as a pairing failure.
 */
export function wizardIssueForProgress(
  progress: WizardProgress,
): WizardIssue | null {
  const kind = progress.failureKind;
  if (!kind) return null;

  const copy = FAILURE_COPY[kind];
  const step =
    kind === 'unknown' && CONNECT_STAGES.has(progress.stage)
      ? 'connect'
      : copy.step;
  const terminal = progress.stage === 'failed';

  const qrActionKey =
    progress.method === 'qr' && kind === 'wrong-pairing-code-or-dropped'
      ? 'wizardFailureQrPairingDroppedAction'
      : progress.method === 'qr' && kind === 'pairing-discovery-timeout'
      ? 'wizardFailureQrDiscoveryTimeoutAction'
      : undefined;

  return {
    kind,
    step,
    titleKey: copy.titleKey,
    actionKey: qrActionKey ?? copy.actionKey,
    severity: terminal ? 'error' : 'warning',
    retryable: progress.retryable,
    key: `${progress.attempt}:${progress.sequence}:${kind}`,
    detail: kind === 'unknown' ? progress.failureDetail : undefined,
  };
}
