/**
 * @file Hook that fetches the project README.md from the server's /readme
 * endpoint so the admin UI "Information" section can render valuable app
 * documentation instead of being empty.
 */

import { useEffect, useState } from 'react';

/**
 * Fetch the README.md content from the server.
 *
 * The content is fetched once on mount and cached for the component's
 * lifetime. Returns `null` while loading, `undefined` if the fetch failed
 * or the README was not found, and a string with the markdown content on
 * success.
 *
 * @returns The README markdown content (`null` = loading, `undefined` = not
 *          found / error, `string` = content).
 */
export function useReadme(): string | null | undefined {
  const [readme, setReadme] = useState<string | null | undefined>(null);

  useEffect(() => {
    let cancelled = false;
    fetch('/readme')
      .then((r) => (r.ok ? r.text() : null))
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
  }, []);

  return readme;
}
