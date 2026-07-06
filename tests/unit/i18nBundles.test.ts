import { describe, expect, it } from 'vitest';
import { en } from '../../ui/src/i18n/ui/en.js';
import { ar } from '../../ui/src/i18n/ui/ar.js';
import { de } from '../../ui/src/i18n/ui/de.js';
import { es } from '../../ui/src/i18n/ui/es.js';
import { fr } from '../../ui/src/i18n/ui/fr.js';
import { hi } from '../../ui/src/i18n/ui/hi.js';
import { ja } from '../../ui/src/i18n/ui/ja.js';
import { ko } from '../../ui/src/i18n/ui/ko.js';
import { pl } from '../../ui/src/i18n/ui/pl.js';
import { pt } from '../../ui/src/i18n/ui/pt.js';
import { ru } from '../../ui/src/i18n/ui/ru.js';
import { zh } from '../../ui/src/i18n/ui/zh.js';

const locales = { ar, de, es, fr, hi, ja, ko, pl, pt, ru, zh } as const;

const enStrings = en as Record<string, string>;

/** Extracts the sorted set of `{placeholder}` tokens present in a string. */
function placeholders(value: string): string[] {
  return (value.match(/\{[a-zA-Z]+\}/g) ?? []).slice().sort();
}

/**
 * Characters that must never appear in a translated value: the Unicode
 * replacement character (mojibake) and a literal backslash (which in practice
 * only appears when an apostrophe was over-escaped, e.g. `l\\\'IP` rendering
 * the backslash literally in the UI). Typographic quotes are NOT banned
 * outright — they are correct punctuation in many locales (German „…“,
 * Russian «…», CJK “…”) when quoting a term inside a sentence. The separate
 * edge-quote check below catches the real defect: a value wrapped in quotes.
 */
const FORBIDDEN_CHARS = ['\uFFFD', '\\'];

/** Any opening/closing quote character; a value must not START with one. */
const LEADING_QUOTE = /^["'«»„“”‚‛]/;

describe('ui i18n bundles', () => {
  const enKeys = new Set(Object.keys(en));

  for (const [locale, bundle] of Object.entries(locales)) {
    const strings = bundle as Record<string, string>;
    const localeKeys = Object.keys(strings);

    // The UI must be fully translated with no English fallback, so every locale
    // must cover the exact English key set — no missing keys and no dead keys.
    it(`${locale} fully covers the English key set`, () => {
      const missing = [...enKeys].filter((key) => !(key in strings));
      const extra = localeKeys.filter((key) => !enKeys.has(key));
      expect(missing, `${locale} is missing keys: ${missing.join(', ')}`).toEqual([]);
      expect(extra, `${locale} has dead keys: ${extra.join(', ')}`).toEqual([]);
    });

    it(`${locale} preserves interpolation placeholders`, () => {
      for (const key of localeKeys) {
        if (!enKeys.has(key)) continue;
        expect(placeholders(strings[key]), `${locale}.${key}`).toEqual(
          placeholders(enStrings[key]),
        );
      }
    });

    it(`${locale} has no machine-translation artifacts`, () => {
      for (const key of localeKeys) {
        const value = strings[key];
        for (const bad of FORBIDDEN_CHARS) {
          expect(value.includes(bad), `${locale}.${key} contains ${JSON.stringify(bad)}`).toBe(
            false,
          );
        }
        expect(value.includes('??'), `${locale}.${key} contains "??"`).toBe(false);
        // A literal '?' is almost always mojibake (an accented/non-ASCII
        // character that failed to encode, e.g. `ACTIVÉ` -> `ACTIV?`). Allow
        // it only where the English source legitimately uses '?'.
        if (enKeys.has(key) && !enStrings[key].includes('?')) {
          expect(
            value.includes('?'),
            `${locale}.${key} contains a stray "?" (mojibake?): ${JSON.stringify(value)}`,
          ).toBe(false);
        }
        const trimmed = value.trim();
        expect(
          LEADING_QUOTE.test(trimmed),
          `${locale}.${key} starts with a quote (wrapped value?): ${JSON.stringify(value)}`,
        ).toBe(false);
      }
    });
  }
});
