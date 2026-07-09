/**
 * Shared i18n type definitions.
 *
 * The canonical key set is derived from the English bundle (`ui/en.ts`),
 * which is the source of truth. All other locales are expected to provide
 * the same keys (missing keys fall back to English at runtime).
 */

/** Supported locale codes. */
export type Locale =
  | 'en'
  | 'pl'
  | 'de'
  | 'fr'
  | 'es'
  | 'pt'
  | 'ru'
  | 'zh'
  | 'ja'
  | 'ko'
  | 'ar'
  | 'hi';

/** Locale option for the language selector dropdown. */
export interface LocaleOption {
  value: Locale;
  label: string;
  /** Emoji flag for the language (shown in the dropdown). */
  flag: string;
}
