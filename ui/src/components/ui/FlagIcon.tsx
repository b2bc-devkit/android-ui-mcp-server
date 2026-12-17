/**
 * `FlagIcon` — flat-style SVG country flag for the language dropdown.
 *
 * The regional-indicator emoji flags this replaces do not exist in Segoe UI
 * Emoji, so on Windows they rendered as bare two-letter codes. These are
 * the flat MIT-licensed flags from the `flag-icons` project, vendored as
 * optimized SVGs under `ui/src/assets/flags/` (see LICENSE.flag-icons.txt
 * there) — only the twelve locales the UI actually supports.
 */
import type React from 'react';
import cnUrl from '../../assets/flags/cn.svg';
import deUrl from '../../assets/flags/de.svg';
import esUrl from '../../assets/flags/es.svg';
import frUrl from '../../assets/flags/fr.svg';
import gbUrl from '../../assets/flags/gb.svg';
import inUrl from '../../assets/flags/in.svg';
import jpUrl from '../../assets/flags/jp.svg';
import krUrl from '../../assets/flags/kr.svg';
import plUrl from '../../assets/flags/pl.svg';
import ptUrl from '../../assets/flags/pt.svg';
import ruUrl from '../../assets/flags/ru.svg';
import saUrl from '../../assets/flags/sa.svg';

const FLAG_URLS: Record<string, string> = {
  cn: cnUrl,
  de: deUrl,
  es: esUrl,
  fr: frUrl,
  gb: gbUrl,
  in: inUrl,
  jp: jpUrl,
  kr: krUrl,
  pl: plUrl,
  pt: ptUrl,
  ru: ruUrl,
  sa: saUrl,
};

/** Props for the {@link FlagIcon} component. */
export interface FlagIconProps {
  /** ISO country code matching a vendored SVG (`assets/flags/<country>.svg`). */
  country: string;
}

/**
 * Renders the flat SVG flag. Purely decorative — the language name next to
 * it carries the meaning, hence the empty alt.
 *
 * @param props - The {@link FlagIconProps} for the component.
 * @returns The flag image element, or `null` for an unknown country code.
 */
export function FlagIcon({ country }: FlagIconProps): React.ReactElement | null {
  const url = FLAG_URLS[country];
  if (!url) return null;
  return <img className="flag-icon" src={url} alt="" aria-hidden="true" />;
}
