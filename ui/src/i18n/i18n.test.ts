import { describe, expect, it } from 'vitest';
import { ar } from './ui/ar.js';
import { de } from './ui/de.js';
import { en } from './ui/en.js';
import { es } from './ui/es.js';
import { fr } from './ui/fr.js';
import { hi } from './ui/hi.js';
import { ja } from './ui/ja.js';
import { ko } from './ui/ko.js';
import { pl } from './ui/pl.js';
import { pt } from './ui/pt.js';
import { ru } from './ui/ru.js';
import { zh } from './ui/zh.js';

const WIZARD_FAILURE_KEYS = [
  'wizardRetry',
  'wizardFailureWrongPairingCodeTitle',
  'wizardFailureWrongPairingCodeAction',
  'wizardFailureQrPairingDroppedAction',
  'wizardFailurePairingEndpointUnreachableTitle',
  'wizardFailurePairingEndpointUnreachableAction',
  'wizardFailureAdbServerFaultTitle',
  'wizardFailureAdbServerFaultAction',
  'wizardFailurePairingDiscoveryTimeoutTitle',
  'wizardFailurePairingDiscoveryTimeoutAction',
  'wizardFailureQrDiscoveryTimeoutAction',
  'wizardFailureConnectDiscoveryTimeoutTitle',
  'wizardFailureConnectDiscoveryTimeoutAction',
  'wizardFailureConnectFailedTitle',
  'wizardFailureConnectFailedAction',
  'wizardFailureConnectVerificationTitle',
  'wizardFailureConnectVerificationAction',
  'wizardFailureUnknownTitle',
  'wizardFailureUnknownAction',
] as const;

const UPDATE_ACTION_KEYS = [
  'updateCheckNow',
  'updateUninstall',
  'updateUninstallConfirmTitle',
  'updateUninstallConfirmDescription',
  'updateUninstallConfirmOk',
  'updateUninstallConfirmCancel',
] as const;

const BUNDLES = { ar, de, en, es, fr, hi, ja, ko, pl, pt, ru, zh };

describe('wizard failure localization', () => {
  it('provides every actionable failure string in every supported locale', () => {
    for (const [locale, bundle] of Object.entries(BUNDLES)) {
      const record = bundle as unknown as Record<string, string>;
      for (const key of WIZARD_FAILURE_KEYS) {
        expect(record[key], `${locale}.${key}`).toBeTypeOf('string');
        expect(record[key]?.trim().length, `${locale}.${key}`).toBeGreaterThan(
          0,
        );
      }
    }
  });

  it('does not silently reuse English copy in non-English bundles', () => {
    const english = en as unknown as Record<string, string>;
    for (const [locale, bundle] of Object.entries(BUNDLES)) {
      if (locale === 'en') continue;
      const record = bundle as unknown as Record<string, string>;
      for (const key of WIZARD_FAILURE_KEYS) {
        expect(record[key], `${locale}.${key}`).not.toBe(english[key]);
      }
    }
  });
});

describe('update action localization', () => {
  it('provides the check-now action and uninstall confirmation in every locale', () => {
    for (const [locale, bundle] of Object.entries(BUNDLES)) {
      const record = bundle as unknown as Record<string, string>;
      for (const key of UPDATE_ACTION_KEYS) {
        expect(record[key], `${locale}.${key}`).toBeTypeOf('string');
        expect(record[key]?.trim().length, `${locale}.${key}`).toBeGreaterThan(0);
      }
    }
  });

  it('does not fall back to English uninstall confirmation copy', () => {
    const english = en as unknown as Record<string, string>;
    for (const [locale, bundle] of Object.entries(BUNDLES)) {
      if (locale === 'en') continue;
      const record = bundle as unknown as Record<string, string>;
      for (const key of UPDATE_ACTION_KEYS) {
        expect(record[key], `${locale}.${key}`).not.toBe(english[key]);
      }
    }
  });
});
