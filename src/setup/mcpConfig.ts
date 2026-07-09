import type { McpConfigFormat } from './mcpClients.js';

/** JSON payload used when writing an MCP server entry. */
export interface SetupServerSpec {
  command: string;
  args: string[];
  env: Record<string, string>;
}

/** High-level install state derived from filesystem and config contents. */
export interface SetupDetectionState {
  installed: boolean;
  alreadyConfigured: boolean;
}

function isPlainObject(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

// biome-ignore lint/complexity/noExcessiveCognitiveComplexity: JSON comment stripper handling strings, escapes, and line/block comments
function stripJsonComments(text: string): string {
  let output = '';
  let inString = false;
  let escaped = false;

  for (let i = 0; i < text.length; i += 1) {
    const char = text[i];
    const next = text[i + 1];

    if (inString) {
      output += char;
      if (escaped) {
        escaped = false;
      } else if (char === '\\') {
        escaped = true;
      } else if (char === '"') {
        inString = false;
      }
      continue;
    }

    if (char === '/' && next === '/') {
      i += 1;
      while (i + 1 < text.length && text[i + 1] !== '\n') {
        i += 1;
      }
      if (i + 1 < text.length) {
        output += '\n';
      }
      continue;
    }

    if (char === '/' && next === '*') {
      i += 1;
      while (i + 1 < text.length && !(text[i] === '*' && text[i + 1] === '/')) {
        i += 1;
      }
      i += 1;
      continue;
    }

    output += char;
    if (char === '"') {
      inString = true;
    }
  }

  return output;
}

function parseConfigObject(text: string | null | undefined): Record<string, unknown> | null {
  if (text == null || text.trim() === '') {
    return null;
  }

  try {
    const parsed: unknown = JSON.parse(stripJsonComments(text));
    return isPlainObject(parsed) ? parsed : null;
  } catch {
    return null;
  }
}

function serverEntryFor(
  format: McpConfigFormat,
  serverSpec: SetupServerSpec,
): Record<string, unknown> {
  return format === 'servers' ? { type: 'stdio', ...serverSpec } : { ...serverSpec };
}

/**
 * Upserts our MCP server entry into the supplied config text.
 *
 * The returned file content is always plain JSON with a trailing newline.
 */
export function upsertMcpConfigText(
  existingText: string | null | undefined,
  format: McpConfigFormat,
  serverKey: string,
  serverSpec: SetupServerSpec,
): string {
  const root = parseConfigObject(existingText) ?? {};
  const config = isPlainObject(root[format]) ? { ...root[format] } : {};
  config[serverKey] = serverEntryFor(format, serverSpec);
  root[format] = config;
  return `${JSON.stringify(root, null, 2)}\n`;
}

/**
 * Determines whether a client is installed and whether our server is already configured.
 */
export function getSetupDetectionState(
  hasDetectDir: boolean,
  hasConfig: boolean,
  hasServerKey: boolean,
): SetupDetectionState {
  return {
    installed: hasDetectDir || hasConfig,
    alreadyConfigured: hasConfig && hasServerKey,
  };
}
