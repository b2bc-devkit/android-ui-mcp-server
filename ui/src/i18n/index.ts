/**
 * Central i18n module for the admin UI.
 *
 * Exports:
 * - `UI_STRINGS` — merged UI string bundles for all locales (English as fallback).
 * - `LOCALE_OPTIONS` — the list of supported locales for the language dropdown.
 * - `detectLocale()` — picks the best locale from `navigator.languages`.
 * - Types: `Locale`, `LocaleOption`, `UiStrings`.
 */

import type { Locale, LocaleOption } from './types.js';

// ─── UI string bundles ─────────────────────────────────────────────────────

import { ar as arUi } from './ui/ar.js';
import { de as deUi } from './ui/de.js';
import { en as enUi } from './ui/en.js';
import { es as esUi } from './ui/es.js';
import { fr as frUi } from './ui/fr.js';
import { hi as hiUi } from './ui/hi.js';
import { ja as jaUi } from './ui/ja.js';
import { ko as koUi } from './ui/ko.js';
import { pl as plUi } from './ui/pl.js';
import { pt as ptUi } from './ui/pt.js';
import { ru as ruUi } from './ui/ru.js';
import { zh as zhUi } from './ui/zh.js';

/** Canonical UI string shape (derived from the English bundle). */
export type UiStrings = typeof enUi;

/**
 * All UI string bundles, keyed by locale.
 * Non-English bundles are spread over the English fallback so missing keys
 * automatically inherit the English value.
 */
export const UI_STRINGS: Record<Locale, UiStrings> = {
  en: enUi,
  pl: { ...enUi, ...plUi },
  de: { ...enUi, ...deUi },
  fr: { ...enUi, ...frUi },
  es: { ...enUi, ...esUi },
  pt: { ...enUi, ...ptUi },
  ru: { ...enUi, ...ruUi },
  zh: { ...enUi, ...zhUi },
  ja: { ...enUi, ...jaUi },
  ko: { ...enUi, ...koUi },
  ar: { ...enUi, ...arUi },
  hi: { ...enUi, ...hiUi },
};

// ─── Locale options ────────────────────────────────────────────────────────

/** Supported locales for the language selector dropdown. */
export const LOCALE_OPTIONS: readonly LocaleOption[] = [
  { value: 'en', label: 'English', country: 'gb' },
  { value: 'pl', label: 'Polski', country: 'pl' },
  { value: 'de', label: 'Deutsch', country: 'de' },
  { value: 'fr', label: 'Français', country: 'fr' },
  { value: 'es', label: 'Español', country: 'es' },
  { value: 'pt', label: 'Português', country: 'pt' },
  { value: 'ru', label: 'Русский', country: 'ru' },
  { value: 'zh', label: '中文', country: 'cn' },
  { value: 'ja', label: '日本語', country: 'jp' },
  { value: 'ko', label: '한국어', country: 'kr' },
  { value: 'ar', label: 'العربية', country: 'sa' },
  { value: 'hi', label: 'हिन्दी', country: 'in' },
] as const;

// ─── Helpers ───────────────────────────────────────────────────────────────

/**
 * Detects the best supported locale from the browser's language preferences.
 * Falls back to `'en'` if no supported locale is found.
 */
export function detectLocale(): Locale {
  const supported = new Set(LOCALE_OPTIONS.map((item) => item.value));
  const candidates = [...(navigator.languages || []), navigator.language].filter(Boolean);
  for (const candidate of candidates) {
    const normalized = String(candidate).toLowerCase();
    const shortCode = normalized.split('-')[0] as Locale;
    if (supported.has(shortCode)) {
      return shortCode;
    }
  }
  return 'en';
}

// ─── Re-exports ────────────────────────────────────────────────────────────

export type { Locale, LocaleOption } from './types.js';
