import { existsSync, promises as fs } from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import {
  getClientDefinitions,
  type McpClientId,
  type McpClientKind,
  normalizePlatform,
  type SetupEnvironment,
  type SetupPlatform,
} from './mcpClients.js';
import { getSetupDetectionState, type SetupServerSpec, upsertMcpConfigText } from './mcpConfig.js';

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

function parseConfigObject(text: string | null | undefined): Record<string, unknown> | null {
  if (text == null || text.trim() === '') {
    return null;
  }

  // biome-ignore lint/complexity/noExcessiveCognitiveComplexity: JSON comment stripper handling strings, escapes, and line/block comments
  const stripJsonComments = (value: string): string => {
    let output = '';
    let inString = false;
    let escaped = false;

    for (let i = 0; i < value.length; i += 1) {
      const char = value[i];
      const next = value[i + 1];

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
        while (i + 1 < value.length && value[i + 1] !== '\n') {
          i += 1;
        }
        if (i + 1 < value.length) {
          output += '\n';
        }
        continue;
      }

      if (char === '/' && next === '*') {
        i += 1;
        while (i + 1 < value.length && !(value[i] === '*' && value[i + 1] === '/')) {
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
  };

  try {
    const parsed: unknown = JSON.parse(stripJsonComments(text));
    return typeof parsed === 'object' && parsed !== null && !Array.isArray(parsed)
      ? (parsed as Record<string, unknown>)
      : null;
  } catch {
    return null;
  }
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
      const parsedConfig = parseConfigObject(configText);
      const configGroup =
        parsedConfig &&
        typeof parsedConfig[client.configFormat] === 'object' &&
        parsedConfig[client.configFormat] !== null &&
        !Array.isArray(parsedConfig[client.configFormat])
          ? (parsedConfig[client.configFormat] as Record<string, unknown>)
          : null;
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
 * (`app/dist/index.js`) packaged builds. electron-builder.yml uses `asar: true`
 * with `asarUnpack: [dist/**, node_modules/**]`, so the server entry point
 * resolves to `resources/app.asar.unpacked/dist/index.js`.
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
