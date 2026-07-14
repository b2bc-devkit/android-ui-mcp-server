import { existsSync, promises as fs } from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import {
  getClientDefinitions,
  type McpClientId,
  type McpClientKind,
  normalizePlatform,
  type SetupEnvironment,
  type SetupPlatform,
} from './mcpClients.js';
import {
  getSetupDetectionState,
  parseConfigGroup,
  type SetupServerSpec,
  upsertMcpConfigText,
} from './mcpConfig.js';

/** Result of probing a single MCP client. */
export interface SetupClientDetection {
  id: McpClientId;
  displayName: string;
  kind: McpClientKind;
  installed: boolean;
  configPath: string | null;
  alreadyConfigured: boolean;
}

/** Result of applying our MCP server to a single client. */
export interface SetupClientApplyResult {
  id: McpClientId;
  ok: boolean;
  created: boolean;
  configPath: string | null;
  error?: string;
}

/** Runtime overrides used for deterministic setup tests. */
export interface SetupRuntimeOverrides {
  platform?: SetupPlatform;
  homeDir?: string;
  env?: SetupEnvironment['env'];
}

/** Runtime overrides for the packaged Electron server spec. */
export interface InstalledServerSpecOptions {
  execPath?: string;
  serverEntry?: string;
}

/**
 * Enumerates installed clients and whether our server is already present in each config.
 */
export async function detectSetupClients(
  runtime: SetupRuntimeOverrides = {},
): Promise<SetupClientDetection[]> {
  const platform = runtime.platform ?? normalizePlatform(process.platform);
  const envInfo: SetupEnvironment = {
    homeDir: runtime.homeDir ?? os.homedir(),
    env: runtime.env ?? process.env,
  };
  const clients = getClientDefinitions(platform, envInfo);

  return Promise.all(
    clients.map(async (client) => {
      const hasDetectDir = client.detectDirs.some((dir) => existsSync(dir));
      const configText = client.configPath ? await readText(client.configPath) : null;
      const configExists = client.configPath ? configText !== null : false;
      const configGroup = parseConfigGroup(configText, client.configFormat);
      const hasServerKey = configGroup
        ? Object.hasOwn(configGroup, 'android-ui-mcp-server')
        : false;
      const state = getSetupDetectionState(hasDetectDir, configExists, hasServerKey);
      return {
        id: client.id,
        displayName: client.displayName,
        kind: client.kind,
        installed: state.installed,
        configPath: client.configPath,
        alreadyConfigured: state.alreadyConfigured,
      };
    }),
  );
}

async function readText(filePath: string): Promise<string | null> {
  try {
    return await fs.readFile(filePath, 'utf8');
  } catch {
    return null;
  }
}

/**
 * Applies our server configuration to the selected clients.
 */
export async function applySetupClients(
  selectedClientIds: readonly McpClientId[],
  serverSpec: SetupServerSpec,
  runtime: SetupRuntimeOverrides = {},
): Promise<SetupClientApplyResult[]> {
  const platform = runtime.platform ?? normalizePlatform(process.platform);
  const envInfo: SetupEnvironment = {
    homeDir: runtime.homeDir ?? os.homedir(),
    env: runtime.env ?? process.env,
  };
  const defs = new Map(getClientDefinitions(platform, envInfo).map((def) => [def.id, def]));

  return Promise.all(
    selectedClientIds.map(async (id) => {
      const def = defs.get(id);
      if (!def) {
        return { id, ok: false, created: false, configPath: null, error: 'Unknown client id.' };
      }

      if (!def.configPath) {
        return {
          id,
          ok: false,
          created: false,
          configPath: null,
          error: 'Client has no config path.',
        };
      }

      try {
        await fs.mkdir(path.dirname(def.configPath), { recursive: true });
        const existingText = await readText(def.configPath);
        const created = existingText == null;
        if (!created) {
          const backupPath = `${def.configPath}.bak`;
          try {
            await fs.access(backupPath);
          } catch {
            await fs.copyFile(def.configPath, backupPath);
          }
        }

        const nextText = upsertMcpConfigText(
          existingText,
          def.configFormat,
          'android-ui-mcp-server',
          serverSpec,
        );
        await fs.writeFile(def.configPath, nextText, 'utf8');
        return { id, ok: true, created, configPath: def.configPath };
      } catch (error: unknown) {
        const err = error as { message?: string };
        return {
          id,
          ok: false,
          created: false,
          configPath: def.configPath,
          error: err.message || 'Unknown error.',
        };
      }
    }),
  );
}

/**
 * Builds the server spec used by the packaged Electron launcher.
 *
 * Supports both asar (`app.asar.unpacked/dist/index.js`) and non-asar
 * (`app/dist/index.js`) packaged builds. The Tauri installer's packaging
 * script (`scripts/packageElectron.mjs`) uses `@electron/asar` with
 * selective unpacking (`asarUnpack: [dist/**, node_modules/**]`), so the
 * server entry point resolves to `resources/app.asar.unpacked/dist/index.js`.
 */
export function buildInstalledAppServerSpec(
  options: InstalledServerSpecOptions = {},
): SetupServerSpec {
  const execPath = options.execPath ?? process.execPath;
  const resourcesPath =
    (process as NodeJS.Process & { resourcesPath?: string }).resourcesPath ??
    path.resolve(path.dirname(execPath), '..', 'Resources');
  const serverEntry = options.serverEntry ?? resolvePackagedServerEntry(resourcesPath);
  return {
    command: execPath,
    args: [serverEntry],
    env: {
      ELECTRON_RUN_AS_NODE: '1',
    },
  };
}

function resolvePackagedServerEntry(resourcesPath: string): string {
  const asarUnpacked = path.join(resourcesPath, 'app.asar.unpacked', 'dist', 'index.js');
  if (existsSync(asarUnpacked)) {
    return asarUnpacked;
  }
  const looseApp = path.join(resourcesPath, 'app', 'dist', 'index.js');
  if (existsSync(looseApp)) {
    return looseApp;
  }
  // Fallback to the asar-unpacked path even if it doesn't exist; callers can
  // override via options.serverEntry when needed.
  return asarUnpacked;
}

function isMainModule(): boolean {
  try {
    return import.meta.url === pathToFileURL(process.argv[1] ?? '').href;
  } catch {
    return false;
  }
}

function getCliArg(name: string): string | undefined {
  const flag = `--${name}`;
  const index = process.argv.findIndex((arg, i) => i > 2 && arg === flag);
  if (index === -1 || index + 1 >= process.argv.length) {
    return undefined;
  }
  return process.argv[index + 1];
}

function hasCliArg(name: string): boolean {
  return process.argv.includes(`--${name}`);
}

async function cliDetect(): Promise<void> {
  const runtime: SetupRuntimeOverrides = {};
  if (hasCliArg('platform')) {
    runtime.platform = normalizePlatform(getCliArg('platform') ?? process.platform);
  }
  if (hasCliArg('home-dir')) {
    runtime.homeDir = getCliArg('home-dir');
  }
  if (hasCliArg('appdata')) {
    runtime.env = { APPDATA: getCliArg('appdata') };
  }

  const clients = await detectSetupClients(runtime);
  const lines: string[] = [];
  for (const client of clients) {
    lines.push(`[${client.id}]`);
    lines.push(`displayName=${client.displayName}`);
    lines.push(`kind=${client.kind}`);
    lines.push(`installed=${client.installed ? 1 : 0}`);
    lines.push(`alreadyConfigured=${client.alreadyConfigured ? 1 : 0}`);
  }
  const output = `${lines.join('\n')}\n`;
  const outfile = getCliArg('outfile');
  if (outfile) {
    await fs.writeFile(outfile, output, 'utf8');
  } else {
    console.log(output);
  }
}

async function cliApply(): Promise<void> {
  const rawIds = getCliArg('ids');
  if (!rawIds) {
    console.error('Missing --ids');
    process.exit(1);
  }
  const ids = rawIds.split(',').filter(Boolean) as McpClientId[];
  const serverSpec = buildInstalledAppServerSpec({
    execPath: getCliArg('exec-path'),
    serverEntry: getCliArg('server-entry'),
  });
  const results = await applySetupClients(ids, serverSpec);
  const failed = results.filter((r) => !r.ok);
  if (failed.length > 0) {
    console.error(JSON.stringify(failed, null, 2));
    process.exit(1);
  }
  console.log(JSON.stringify(results, null, 2));
}

if (isMainModule()) {
  const command = process.argv[2];
  if (command === 'detect') {
    cliDetect().catch((error) => {
      console.error(error);
      process.exit(1);
    });
  } else if (command === 'apply') {
    cliApply().catch((error) => {
      console.error(error);
      process.exit(1);
    });
  } else {
    console.error('Usage: node setup/index.js <detect|apply> [options]');
    process.exit(1);
  }
}
