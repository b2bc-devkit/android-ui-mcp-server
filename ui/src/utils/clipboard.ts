/**
 * Clipboard helper — `navigator.clipboard.writeText` can throw
 * `NotAllowedError` in the Tauri WebView (not a secure context) or when the
 * document isn't focused, so a textarea-based `execCommand('copy')` fallback
 * is used when the async clipboard API is unavailable or rejected.
 *
 * @param text - The text to copy to the clipboard.
 */
export function copyTextToClipboard(text: string): void {
  const fallbackCopy = (str: string) => {
    try {
      const textarea = document.createElement('textarea');
      textarea.value = str;
      textarea.style.position = 'fixed';
      textarea.style.opacity = '0';
      document.body.appendChild(textarea);
      textarea.select();
      document.execCommand('copy');
      document.body.removeChild(textarea);
    } catch {
      // best-effort — clipboard not available
    }
  };
  if (navigator.clipboard?.writeText) {
    navigator.clipboard.writeText(text).catch(() => fallbackCopy(text));
  } else {
    fallbackCopy(text);
  }
}
