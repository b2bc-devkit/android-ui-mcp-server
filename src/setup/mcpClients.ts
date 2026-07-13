/**
 * Registry of known MCP clients (IDEs and AI agents) that can host the
 * Android UI MCP Server, plus the per-OS location and JSON shape of each
 * client's MCP configuration file.
 *
 * This module is pure data + path resolution (no filesystem access), so it can
 * be unit-tested by injecting a platform and environment. Detection of which
 * clients are actually installed lives in `detect.ts`; writing entries into a
 * client's config lives in `writeConfig.ts`.
 */

/** Supported host platforms (mirrors `NodeJS.Platform` values we care about). */
export type SetupPlatform = 'win32' | 'darwin' | 'linux';

/**
 * The serialization format used by a client's MCP config file.
 *
 * - `mcpServers` — JSON with a top-level `mcpServers` object (Claude, Cursor,
 *   Windsurf / Devin, Cline, Roo Code, Antigravity).
 * - `servers` — JSON with a top-level `servers` array/object (VS Code `mcp.json`,
 *   entries carry an explicit `type`).
 * - `toml-mcp-servers` — TOML with `[mcp_servers.<name>]` tables (OpenAI Codex).
 */
export type McpConfigFormat = 'mcpServers' | 'servers' | 'toml-mcp-servers';

/** Stable identifiers for the clients we know how to configure. */
export type McpClientId =
  | 'claude-desktop'
  | 'claude-code'
  | 'cursor'
  | 'windsurf'
  | 'vscode'
  | 'vscode-insiders'
  | 'antigravity'
  | 'codex'
  | 'cline'
  | 'roo-code';

/** Category used purely for display/grouping in the setup wizard. */
export type McpClientKind = 'ide' | 'agent';

/**
 * A minimal view of the environment needed to resolve config paths.
 * Injected so tests don't depend on the real process environment.
 */
export interface SetupEnvironment {
  /** Absolute path to the user's home directory. */
  homeDir: string;
  /** Raw environment variables (e.g. `APPDATA`, `XDG_CONFIG_HOME`). */
  env: Record<string, string | undefined>;
}

/** A known MCP client and everything needed to detect and configure it. */
export interface McpClientDefinition {
  /** Stable identifier (used as a map key and in the UI). */
  id: McpClientId;
  /** Human-readable name shown in the setup wizard. */
  displayName: string;
  /** Whether this is an IDE or a standalone AI agent (for grouping). */
  kind: McpClientKind;
  /** JSON key under which servers are stored in this client's config. */
  configFormat: McpConfigFormat;
  /**
   * Absolute path to this client's MCP config file on the given platform,
   * or `null` if the client is not available on that platform.
   */
  configPath: string | null;
  /**
   * Directories whose existence indicates the client is installed / has been
   * run at least once. Detection treats the client as installed if any of
   * these (or the config file itself) exists.
   */
  detectDirs: string[];
}

/** Joins path segments with the separator appropriate for `platform`. */
function joinPath(platform: SetupPlatform, ...segments: string[]): string {
  const sep = platform === 'win32' ? '\\' : '/';
  return segments
    .filter((segment) => segment.length > 0)
    .join(sep)
    .replace(/[\\/]+/g, sep);
}

/** Resolves `%APPDATA%` on Windows, falling back to the conventional path. */
function appData(platform: SetupPlatform, envInfo: SetupEnvironment): string {
  return envInfo.env.APPDATA ?? joinPath(platform, envInfo.homeDir, 'AppData', 'Roaming');
}

/** Resolves the XDG config home on Linux (`~/.config` by default). */
function xdgConfigHome(platform: SetupPlatform, envInfo: SetupEnvironment): string {
  return envInfo.env.XDG_CONFIG_HOME ?? joinPath(platform, envInfo.homeDir, '.config');
}

/** macOS "Application Support" directory for the current user. */
function macAppSupport(platform: SetupPlatform, envInfo: SetupEnvironment): string {
  return joinPath(platform, envInfo.homeDir, 'Library', 'Application Support');
}

/**
 * Resolves the config directory used by VS Code family editors, which store
 * user data under an app-specific folder that differs per platform.
 */
function vscodeUserDir(platform: SetupPlatform, envInfo: SetupEnvironment, appDir: string): string {
  switch (platform) {
    case 'win32':
      return joinPath(platform, appData(platform, envInfo), appDir, 'User');
    case 'darwin':
      return joinPath(platform, macAppSupport(platform, envInfo), appDir, 'User');
    default:
      return joinPath(platform, xdgConfigHome(platform, envInfo), appDir, 'User');
  }
}

/**
 * Resolves VS Code's extension globalStorage directory for a specific extension
 * ID. Used by VS Code extension-based clients (Cline, Roo Code).
 */
function vscodeExtensionGlobalStorage(
  platform: SetupPlatform,
  envInfo: SetupEnvironment,
  appDir: string,
  extensionId: string,
): string {
  return joinPath(platform, vscodeUserDir(platform, envInfo, appDir), 'globalStorage', extensionId);
}

/** Resolves the directory that holds Claude Desktop's config, per platform. */
function claudeDesktopDir(platform: SetupPlatform, envInfo: SetupEnvironment): string {
  switch (platform) {
    case 'win32':
      return joinPath(platform, appData(platform, envInfo), 'Claude');
    case 'darwin':
      return joinPath(platform, macAppSupport(platform, envInfo), 'Claude');
    default:
      return joinPath(platform, xdgConfigHome(platform, envInfo), 'Claude');
  }
}

/**
 * Builds the full list of known MCP client definitions for a platform.
 *
 * @param platform - Target platform.
 * @param envInfo - Home directory and environment variables.
 * @returns One {@link McpClientDefinition} per known client.
 */
export function getClientDefinitions(
  platform: SetupPlatform,
  envInfo: SetupEnvironment,
): McpClientDefinition[] {
  const home = envInfo.homeDir;
  const claudeDir = claudeDesktopDir(platform, envInfo);
  const cursorDir = joinPath(platform, home, '.cursor');
  const windsurfDir = joinPath(platform, home, '.codeium', 'windsurf');
  const vscodeUser = vscodeUserDir(platform, envInfo, 'Code');
  const vscodeInsidersUser = vscodeUserDir(platform, envInfo, 'Code - Insiders');
  const clineDir = vscodeExtensionGlobalStorage(
    platform,
    envInfo,
    'Code',
    'saoudrizwan.claude-dev',
  );
  const rooCodeDir = vscodeExtensionGlobalStorage(
    platform,
    envInfo,
    'Code',
    'rooveterinaryinc.roo-cline',
  );
  const antigravityDir = joinPath(platform, home, '.gemini', 'antigravity');
  const codexDir = joinPath(platform, home, '.codex');

  return [
    {
      id: 'claude-desktop',
      displayName: 'Claude Desktop',
      kind: 'agent',
      configFormat: 'mcpServers',
      configPath: joinPath(platform, claudeDir, 'claude_desktop_config.json'),
      detectDirs: [claudeDir],
    },
    {
      id: 'claude-code',
      displayName: 'Claude Code',
      kind: 'agent',
      configFormat: 'mcpServers',
      configPath: joinPath(platform, home, '.claude.json'),
      detectDirs: [joinPath(platform, home, '.claude')],
    },
    {
      id: 'cursor',
      displayName: 'Cursor',
      kind: 'ide',
      configFormat: 'mcpServers',
      configPath: joinPath(platform, cursorDir, 'mcp.json'),
      detectDirs: [cursorDir],
    },
    {
      id: 'windsurf',
      displayName: 'Windsurf / Devin',
      kind: 'ide',
      configFormat: 'mcpServers',
      configPath: joinPath(platform, windsurfDir, 'mcp_config.json'),
      detectDirs: [windsurfDir, joinPath(platform, home, '.codeium')],
    },
    {
      id: 'vscode',
      displayName: 'VS Code',
      kind: 'ide',
      configFormat: 'servers',
      configPath: joinPath(platform, vscodeUser, 'mcp.json'),
      detectDirs: [vscodeUser],
    },
    {
      id: 'vscode-insiders',
      displayName: 'VS Code Insiders',
      kind: 'ide',
      configFormat: 'servers',
      configPath: joinPath(platform, vscodeInsidersUser, 'mcp.json'),
      detectDirs: [vscodeInsidersUser],
    },
    {
      id: 'antigravity',
      displayName: 'Antigravity',
      kind: 'agent',
      configFormat: 'mcpServers',
      configPath: joinPath(platform, antigravityDir, 'mcp_config.json'),
      detectDirs: [antigravityDir, joinPath(platform, home, '.gemini')],
    },
    {
      id: 'codex',
      displayName: 'OpenAI Codex',
      kind: 'agent',
      configFormat: 'toml-mcp-servers',
      configPath: joinPath(platform, codexDir, 'config.toml'),
      detectDirs: [codexDir],
    },
    {
      id: 'cline',
      displayName: 'Cline',
      kind: 'ide',
      configFormat: 'mcpServers',
      configPath: joinPath(platform, clineDir, 'settings', 'cline_mcp_settings.json'),
      detectDirs: [clineDir],
    },
    {
      id: 'roo-code',
      displayName: 'Roo Code',
      kind: 'ide',
      configFormat: 'mcpServers',
      configPath: joinPath(platform, rooCodeDir, 'settings', 'mcp_settings.json'),
      detectDirs: [rooCodeDir],
    },
  ];
}

/** Normalizes a raw `process.platform` value to a {@link SetupPlatform}. */
export function normalizePlatform(raw: string): SetupPlatform {
  if (raw === 'win32' || raw === 'darwin') return raw;
  return 'linux';
}
