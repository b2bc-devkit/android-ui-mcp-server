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

import { en as enUi } from './ui/en.js';
import { pl as plUi } from './ui/pl.js';
import { de as deUi } from './ui/de.js';
import { fr as frUi } from './ui/fr.js';
import { es as esUi } from './ui/es.js';
import { pt as ptUi } from './ui/pt.js';
import { ru as ruUi } from './ui/ru.js';
import { zh as zhUi } from './ui/zh.js';
import { ja as jaUi } from './ui/ja.js';
import { ko as koUi } from './ui/ko.js';
import { ar as arUi } from './ui/ar.js';
import { hi as hiUi } from './ui/hi.js';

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
  { value: 'en', label: 'English' },
  { value: 'pl', label: 'Polski' },
  { value: 'de', label: 'Deutsch' },
  { value: 'fr', label: 'Français' },
  { value: 'es', label: 'Español' },
  { value: 'pt', label: 'Português' },
  { value: 'ru', label: 'Русский' },
  { value: 'zh', label: '中文' },
  { value: 'ja', label: '日本語' },
  { value: 'ko', label: '한국어' },
  { value: 'ar', label: 'العربية' },
  { value: 'hi', label: 'हिन्दी' },
] as const;

// ─── Helpers ───────────────────────────────────────────────────────────────

/**
 * Detects the best supported locale from the browser's language preferences.
 * Falls back to `'en'` if no supported locale is found.
 */
export function detectLocale(): Locale {
  const supported = LOCALE_OPTIONS.map((item) => item.value);
  const candidates = [...(navigator.languages || []), navigator.language].filter(Boolean);
  for (const candidate of candidates) {
    const normalized = String(candidate).toLowerCase();
    const shortCode = normalized.split('-')[0] as Locale;
    if (supported.includes(shortCode)) {
      return shortCode;
    }
  }
  return 'en';
}

// ─── Re-exports ────────────────────────────────────────────────────────────

export type { Locale, LocaleOption } from './types.js';
