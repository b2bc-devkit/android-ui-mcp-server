import { describe, expect, it } from 'vitest';
import {
  getClientDefinitions,
  type McpClientId,
  type McpClientKind,
  type McpConfigFormat,
  normalizePlatform,
  type SetupEnvironment,
} from '../../src/setup/mcpClients.js';

const HOME = 'C:\\Users\\Administrator';
const POSIX_HOME = '/home/dev';
const setupClientRegistryTypes: [McpConfigFormat, McpClientKind] | null = null;

function byId(platform: 'win32' | 'darwin' | 'linux', envInfo: SetupEnvironment) {
  const map = new Map<McpClientId, string | null>();
  for (const def of getClientDefinitions(platform, envInfo)) {
    map.set(def.id, def.configPath);
  }
  return map;
}

describe('normalizePlatform', () => {
  it('passes through win32 and darwin, folds everything else to linux', () => {
    expect(setupClientRegistryTypes).toBeNull();
    expect(normalizePlatform('win32')).toBe('win32');
    expect(normalizePlatform('darwin')).toBe('darwin');
    expect(normalizePlatform('linux')).toBe('linux');
    expect(normalizePlatform('freebsd')).toBe('linux');
  });
});

describe('getClientDefinitions', () => {
  it('returns every known client exactly once', () => {
    const defs = getClientDefinitions('linux', { homeDir: POSIX_HOME, env: {} });
    expect(defs.map((d) => d.id).sort()).toEqual(
      [
        'antigravity',
        'cline',
        'claude-code',
        'claude-desktop',
        'codex',
        'cursor',
        'roo-code',
        'vscode',
        'vscode-insiders',
        'windsurf',
      ].sort(),
    );
  });

  it('resolves Windows paths using %APPDATA%', () => {
    const paths = byId('win32', {
      homeDir: HOME,
      env: { APPDATA: 'C:\\Users\\Administrator\\AppData\\Roaming' },
    });
    expect(paths.get('claude-desktop')).toBe(
      'C:\\Users\\Administrator\\AppData\\Roaming\\Claude\\claude_desktop_config.json',
    );
    expect(paths.get('vscode')).toBe(
      'C:\\Users\\Administrator\\AppData\\Roaming\\Code\\User\\mcp.json',
    );
    expect(paths.get('cursor')).toBe('C:\\Users\\Administrator\\.cursor\\mcp.json');
  });

  it('falls back to a conventional AppData path when %APPDATA% is unset', () => {
    const paths = byId('win32', { homeDir: HOME, env: {} });
    expect(paths.get('claude-desktop')).toContain('AppData\\Roaming\\Claude');
  });

  it('resolves macOS paths under Application Support', () => {
    const paths = byId('darwin', { homeDir: '/Users/dev', env: {} });
    expect(paths.get('claude-desktop')).toBe(
      '/Users/dev/Library/Application Support/Claude/claude_desktop_config.json',
    );
    expect(paths.get('vscode')).toBe('/Users/dev/Library/Application Support/Code/User/mcp.json');
  });

  it('honors XDG_CONFIG_HOME on Linux and falls back to ~/.config', () => {
    const withXdg = byId('linux', {
      homeDir: POSIX_HOME,
      env: { XDG_CONFIG_HOME: '/home/dev/.myconfig' },
    });
    expect(withXdg.get('vscode')).toBe('/home/dev/.myconfig/Code/User/mcp.json');

    const noXdg = byId('linux', { homeDir: POSIX_HOME, env: {} });
    expect(noXdg.get('vscode')).toBe('/home/dev/.config/Code/User/mcp.json');
    expect(noXdg.get('windsurf')).toBe('/home/dev/.codeium/windsurf/mcp_config.json');
    expect(noXdg.get('claude-code')).toBe('/home/dev/.claude.json');
  });

  it('assigns the correct config format per client', () => {
    const defs = getClientDefinitions('linux', { homeDir: POSIX_HOME, env: {} });
    const format = new Map(defs.map((d) => [d.id, d.configFormat]));
    expect(format.get('vscode')).toBe('servers');
    expect(format.get('vscode-insiders')).toBe('servers');
    expect(format.get('claude-desktop')).toBe('mcpServers');
    expect(format.get('cursor')).toBe('mcpServers');
    expect(format.get('codex')).toBe('toml-mcp-servers');
  });

  it('resolves new agent paths on Linux', () => {
    const paths = byId('linux', { homeDir: POSIX_HOME, env: {} });
    expect(paths.get('antigravity')).toBe('/home/dev/.gemini/antigravity/mcp_config.json');
    expect(paths.get('codex')).toBe('/home/dev/.codex/config.toml');
  });

  it('resolves VS Code extension globalStorage paths', () => {
    const paths = byId('linux', { homeDir: POSIX_HOME, env: {} });
    expect(paths.get('cline')).toBe(
      '/home/dev/.config/Code/User/globalStorage/saoudrizwan.claude-dev/settings/cline_mcp_settings.json',
    );
    expect(paths.get('roo-code')).toBe(
      '/home/dev/.config/Code/User/globalStorage/rooveterinaryinc.roo-cline/settings/mcp_settings.json',
    );
  });
});
