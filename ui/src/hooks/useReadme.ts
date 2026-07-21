/**
 * @file Hook that fetches the project README from the server's /readme
 * endpoint so the admin UI "About" section can render valuable app
 * documentation in the user's selected language.
 */

import { useEffect, useState } from 'react';
import type { Locale } from '../i18n/types.js';
import { nativeClient } from '../nativeClient.js';

/**
 * Fetch the README content from the server, localized to the given locale.
 *
 * The content is fetched whenever the `locale` changes. Returns `null` while
 * loading, `undefined` if the fetch failed or the README was not found, and
 * a string with the markdown content on success.
 *
 * @param locale - The active UI locale (used to request a localized README).
 * @returns The README markdown content (`null` = loading, `undefined` = not
 *          found / error, `string` = content).
 */
export function useReadme(locale: Locale): string | null | undefined {
  const [readme, setReadme] = useState<string | null | undefined>(null);

  useEffect(() => {
    let cancelled = false;
    setReadme(null);
    nativeClient
      .commandText('readme', { lang: locale })
      .then((content) => {
        if (cancelled) return;
        setReadme(content && content.length > 0 ? content : undefined);
      })
      .catch(() => {
        if (cancelled) return;
        setReadme(undefined);
      });
    return () => {
      cancelled = true;
    };
  }, [locale]);

  return readme;
}
