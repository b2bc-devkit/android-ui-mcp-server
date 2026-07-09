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
