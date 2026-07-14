import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import {
  applySetupClients,
  buildInstalledAppServerSpec,
  detectSetupClients,
} from '../../src/setup/index.js';
import { getClientDefinitions } from '../../src/setup/mcpClients.js';
import {
  getSetupDetectionState,
  type SetupServerSpec,
  upsertMcpConfigText,
} from '../../src/setup/mcpConfig.js';

function parseJson(text: string): Record<string, unknown> {
  return JSON.parse(text) as Record<string, unknown>;
}

async function withTempDir<T>(fn: (root: string) => Promise<T> | T): Promise<T> {
  const root = mkdtempSync(path.join(os.tmpdir(), 'android-mcp-setup-'));
  try {
    return await fn(root);
  } finally {
    rmSync(root, { recursive: true, force: true });
  }
}

describe('setup config transform', () => {
  const serverSpec: SetupServerSpec = {
    command: 'node',
    args: ['server.js'],
    env: { ELECTRON_RUN_AS_NODE: '1' },
  };

  it('writes a new mcpServers config', () => {
    const text = upsertMcpConfigText(null, 'mcpServers', 'android-ui-mcp-server', serverSpec);
    expect(text).toBe(
      '{\n' +
        '  "mcpServers": {\n' +
        '    "android-ui-mcp-server": {\n' +
        '      "command": "node",\n' +
        '      "args": [\n' +
        '        "server.js"\n' +
        '      ],\n' +
        '      "env": {\n' +
        '        "ELECTRON_RUN_AS_NODE": "1"\n' +
        '      }\n' +
        '    }\n' +
        '  }\n' +
        '}\n',
    );
  });

  it('preserves unrelated servers and is idempotent', () => {
    const original =
      '{\n  "mcpServers": {\n    "other": {\n      "command": "npx"\n    }\n  }\n}\n';
    const first = upsertMcpConfigText(original, 'mcpServers', 'android-ui-mcp-server', serverSpec);
    const second = upsertMcpConfigText(first, 'mcpServers', 'android-ui-mcp-server', serverSpec);
    expect(second).toBe(first);
    expect(parseJson(second).mcpServers).toMatchObject({
      other: { command: 'npx' },
      'android-ui-mcp-server': {
        command: 'node',
        args: ['server.js'],
        env: { ELECTRON_RUN_AS_NODE: '1' },
      },
    });
  });

  it('strips JSONC comments before parsing', () => {
    const original = [
      '// comment',
      '{',
      '  /* block comment */',
      '  "mcpServers": {',
      '    "other": {',
      '      "command": "npx" // keep',
      '    }',
      '  }',
      '}',
      '',
    ].join('\n');
    const text = upsertMcpConfigText(original, 'mcpServers', 'android-ui-mcp-server', serverSpec);
    expect(parseJson(text)).toMatchObject({
      mcpServers: {
        other: { command: 'npx' },
        'android-ui-mcp-server': {
          command: 'node',
          args: ['server.js'],
          env: { ELECTRON_RUN_AS_NODE: '1' },
        },
      },
    });
  });

  it('adds type stdio only for servers format', () => {
    const serversText = upsertMcpConfigText(null, 'servers', 'android-ui-mcp-server', serverSpec);
    const mcpServersText = upsertMcpConfigText(
      null,
      'mcpServers',
      'android-ui-mcp-server',
      serverSpec,
    );
    const serversEntry = parseJson(serversText).servers as Record<string, unknown>;
    const mcpServersEntry = parseJson(mcpServersText).mcpServers as Record<string, unknown>;
    expect(serversEntry['android-ui-mcp-server']).toMatchObject({
      type: 'stdio',
      command: 'node',
      args: ['server.js'],
      env: { ELECTRON_RUN_AS_NODE: '1' },
    });
    expect(mcpServersEntry['android-ui-mcp-server']).toMatchObject({
      command: 'node',
      args: ['server.js'],
      env: { ELECTRON_RUN_AS_NODE: '1' },
    });
    expect(mcpServersEntry['android-ui-mcp-server']).not.toHaveProperty('type');
  });

  it('writes a new TOML mcp_servers config', () => {
    const text = upsertMcpConfigText(null, 'toml-mcp-servers', 'android-ui-mcp-server', serverSpec);
    expect(text).toContain('[mcp_servers.android-ui-mcp-server]');
    expect(text).toContain('command = "node"');
    expect(text).toContain('enabled = true');
    expect(text).toContain('[mcp_servers.android-ui-mcp-server.env]');
    expect(text).toContain('ELECTRON_RUN_AS_NODE = "1"');
  });

  it('preserves unrelated TOML servers and is idempotent', () => {
    const original = '[mcp_servers.other]\ncommand = "npx"\n';
    const first = upsertMcpConfigText(
      original,
      'toml-mcp-servers',
      'android-ui-mcp-server',
      serverSpec,
    );
    const second = upsertMcpConfigText(
      first,
      'toml-mcp-servers',
      'android-ui-mcp-server',
      serverSpec,
    );
    expect(second).toBe(first);
    expect(first).toContain('[mcp_servers.other]');
    expect(first).toContain('[mcp_servers.android-ui-mcp-server]');
  });
});

describe('setup detection state', () => {
  it('derives installed and alreadyConfigured flags', () => {
    expect(getSetupDetectionState(false, false, false)).toEqual({
      installed: false,
      alreadyConfigured: false,
    });
    expect(getSetupDetectionState(true, false, false)).toEqual({
      installed: true,
      alreadyConfigured: false,
    });
    expect(getSetupDetectionState(false, true, false)).toEqual({
      installed: true,
      alreadyConfigured: false,
    });
    expect(getSetupDetectionState(false, true, true)).toEqual({
      installed: true,
      alreadyConfigured: true,
    });
  });
});

describe('setup runtime helpers', () => {
  it('detects and applies a client config in a real temp dir', async () => {
    await withTempDir(async (root) => {
      const homeDir = path.join(root, 'home');
      const claudeCodeDef = getClientDefinitions('linux', { homeDir, env: {} }).find(
        (def) => def.id === 'claude-code',
      );
      expect(claudeCodeDef?.configPath).toBeTruthy();
      const configPath = claudeCodeDef?.configPath ?? '';
      const backupPath = `${configPath}.bak`;
      const claudeDir = path.join(homeDir, '.claude');
      mkdirSync(claudeDir, { recursive: true });
      writeFileSync(
        configPath,
        [
          '{',
          '  // existing config',
          '  "mcpServers": {',
          '    "other": {',
          '      "command": "npx"',
          '    }',
          '  }',
          '}',
          '',
        ].join('\n'),
        'utf8',
      );

      const detected = await detectSetupClients({ platform: 'linux', homeDir, env: {} });
      const claudeCode = detected.find((item) => item.id === 'claude-code');
      expect(claudeCode).toMatchObject({
        installed: true,
        alreadyConfigured: false,
      });
      expect(claudeCode?.configPath).toBe(configPath);

      const results = await applySetupClients(
        ['claude-code'],
        buildInstalledAppServerSpec({
          execPath: '/custom/electron',
          serverEntry: '/app.asar.unpacked/dist/index.js',
        }),
        { platform: 'linux', homeDir, env: {} },
      );

      expect(results).toEqual([
        {
          id: 'claude-code',
          ok: true,
          created: false,
          configPath,
        },
      ]);
      expect(existsSync(backupPath)).toBe(true);
      expect(readFileSync(backupPath, 'utf8')).toContain('"other"');

      const written = parseJson(readFileSync(configPath, 'utf8'));
      expect(written).toMatchObject({
        mcpServers: {
          other: { command: 'npx' },
          'android-ui-mcp-server': {
            command: '/custom/electron',
            args: ['/app.asar.unpacked/dist/index.js'],
            env: { ELECTRON_RUN_AS_NODE: '1' },
          },
        },
      });
    });
  });
});

describe('installer page parity with dashboard setup section', () => {
  it('lists the same MCP clients in the same order as getClientDefinitions', () => {
    // The Tauri installer's mcp_clients.rs contains the client list in
    // `McpClientDef { id: "<id>", ... }` entries. We extract the IDs in
    // order and verify they match the dashboard's getClientDefinitions.
    const rust = readFileSync('installer/src-tauri/src/mcp_clients.rs', 'utf8');
    const matches = [...rust.matchAll(/id: "([^"]+)"/g)];
    const installerIds = matches.map((m) => m[1]);

    const dashboardIds = getClientDefinitions('win32', {
      homeDir: '/home/user',
      env: {},
    }).map((c) => c.id);

    expect(installerIds).toEqual(dashboardIds);
  });
});
