/**
 * Escapes regex special characters in a string so it can be used safely in a RegExp.
 *
 * @param value - The raw string to escape.
 * @returns The escaped string with regex metacharacters backslash-escaped.
 */
export const escapeRegex = (value: string): string => value.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');

/**
 * Replaces `{key}` placeholders in a template string with corresponding values from params.
 * Missing keys resolve to an empty string.
 *
 * @param template - The template string containing `{key}` placeholders.
 * @param params - A map of placeholder keys to their replacement values.
 * @returns The formatted string with placeholders substituted.
 */
export const formatTemplate = (
  template: string,
  params: Record<string, string | number>,
): string => {
  return template.replace(/\{(\w+)\}/g, (_match, key) => String(params[key] ?? ''));
};

/**
 * Serializes a value to a pretty-printed JSON string, truncating long string values.
 *
 * String values longer than `maxLength` are truncated to
 * `${value.slice(0, maxLength)}…(${value.length})` to keep output concise.
 *
 * @param value - The value to serialize.
 * @param maxLength - Maximum length before a string value is truncated. Defaults to 200.
 * @returns The formatted JSON string.
 */
export const formatJson = (value: unknown, maxLength = 200): string => {
  return JSON.stringify(
    value,
    (_k, v) => {
      if (typeof v === 'string' && v.length > maxLength) {
        return `${v.slice(0, maxLength)}…(${v.length})`;
      }
      return v;
    },
    2,
  );
};

/**
 * Formats a millisecond duration as a compact human-readable uptime string
 * (`2d 5h`, `5h 14m`, `3m 42s`, `12s`) — the largest two non-zero units,
 * dropping smaller units once a bigger one is present. Under one minute the
 * seconds are shown alone so the ticking status-bar counter stays exact.
 *
 * @param ms - The duration in milliseconds.
 * @returns The compact human-readable duration.
 */
export const formatUptime = (ms: number): string => {
  const totalSeconds = Math.max(0, Math.floor(ms / 1000));
  const days = Math.floor(totalSeconds / 86_400);
  const hours = Math.floor((totalSeconds % 86_400) / 3600);
  const minutes = Math.floor((totalSeconds % 3600) / 60);
  const seconds = totalSeconds % 60;
  if (days > 0) return hours > 0 ? `${days}d ${hours}h` : `${days}d`;
  if (hours > 0) return minutes > 0 ? `${hours}h ${minutes}m` : `${hours}h`;
  if (minutes > 0) return `${minutes}m ${seconds}s`;
  return `${seconds}s`;
};
