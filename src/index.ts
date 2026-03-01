/**
 * Android MCP Server - Main Entry Point
 * 
 * This server provides MCP (Model Context Protocol) tools for Android device
 * automation using ADB and UIAutomator2.
 */

import { Server } from '@modelcontextprotocol/sdk/server/index.js';
import { StdioServerTransport } from '@modelcontextprotocol/sdk/server/stdio.js';
import * as fs from 'fs';
import * as readline from 'readline';
import {
  CallToolRequestSchema,
  ListToolsRequestSchema,
  ErrorCode,
  McpError
} from '@modelcontextprotocol/sdk/types.js';
import { getAdbClient } from './adb/adbClient.js';
import { getToolDefinitions, executeTool, listTools } from './tools/registry.js';

// Server metadata
const SERVER_NAME = 'Android UI MCP Server';
const SERVER_VERSION = '1.0.0';

interface StartupWifiConfig {
  connectAddress?: string;
  pairingAddress?: string;
  pairingCode?: string;
}

interface CliWifiArgs {
  pairingAddress?: string;
  pairingIp?: string;
  pairingPort?: string;
  pairingCode?: string;
  connectAddress?: string;
  connectIp?: string;
  connectPort?: string;
}

function normalizeBool(value: string | undefined): boolean {
  if (!value) return false;
  const v = value.trim().toLowerCase();
  return v === '1' || v === 'true' || v === 'yes' || v === 'on';
}

function hasCliFlag(...flags: string[]): boolean {
  return process.argv.some((arg) => flags.includes(arg));
}

function getCliArgValue(...flags: string[]): string | undefined {
  for (let i = 0; i < process.argv.length; i++) {
    const arg = process.argv[i];

    for (const flag of flags) {
      if (arg === flag) {
        const next = process.argv[i + 1];
        if (next && !next.startsWith('--')) {
          return next.trim();
        }
      }

      if (arg.startsWith(`${flag}=`)) {
        return arg.slice(flag.length + 1).trim();
      }
    }
  }

  return undefined;
}

function composeAddress(ip?: string, port?: string): string | undefined {
  if (!ip) return undefined;
  if (!port) return ip;
  return `${ip}:${port}`;
}

function getCliWifiConfig(): CliWifiArgs {
  return {
    pairingAddress: getCliArgValue('--pairing-address', '--pair-address', '--adb-pair-address'),
    pairingIp: getCliArgValue('--pairing-ip', '--pair-ip', '--adb-pair-ip'),
    pairingPort: getCliArgValue('--pairing-port', '--pair-port', '--adb-pair-port'),
    pairingCode: getCliArgValue('--pairing-code', '--pair-code', '--adb-pair-code'),
    connectAddress: getCliArgValue('--connect-address', '--adb-connect-address', '--device-address'),
    connectIp: getCliArgValue('--connect-ip', '--device-ip', '--adb-connect-ip'),
    connectPort: getCliArgValue('--connect-port', '--device-port', '--adb-connect-port')
  };
}

function isForcedWifiPromptEnabled(): boolean {
  if (hasCliFlag('--force-wifi-prompt', '--wifi-setup')) {
    return true;
  }

  return normalizeBool(process.env.ADB_WIFI_FORCE_PROMPT);
}

function extractHost(ipWithPort: string): string {
  const idx = ipWithPort.indexOf(':');
  return idx === -1 ? ipWithPort : ipWithPort.slice(0, idx);
}

function openTtyReadline(): {
  rl: readline.Interface;
  input: fs.ReadStream;
  output: fs.WriteStream;
} | null {
  if (process.platform === 'win32') {
    return null;
  }

  if (!fs.existsSync('/dev/tty')) {
    return null;
  }

  try {
    const input = fs.createReadStream('/dev/tty');
    const output = fs.createWriteStream('/dev/tty');
    const rl = readline.createInterface({ input, output });
    return { rl, input, output };
  } catch {
    return null;
  }
}

function askQuestion(rl: readline.Interface, prompt: string): Promise<string> {
  return new Promise((resolve) => {
    rl.question(prompt, (answer) => resolve(answer.trim()));
  });
}

async function getStartupWifiConfig(forcePrompt: boolean): Promise<StartupWifiConfig | null> {
  const cli = getCliWifiConfig();
  const cliPairingAddress = cli.pairingAddress || composeAddress(cli.pairingIp, cli.pairingPort);
  const cliConnectAddress = cli.connectAddress || composeAddress(cli.connectIp, cli.connectPort);

  if (cliPairingAddress || cli.pairingCode || cliConnectAddress) {
    return {
      pairingAddress: cliPairingAddress,
      pairingCode: cli.pairingCode,
      connectAddress: cliConnectAddress
    };
  }

  // Environment-first config for non-interactive launches.
  // Hard migration: only new granular env vars (VS Code settings / servers.json).
  const envPairingIp = process.env.ADB_WIFI_PAIRING_IP?.trim();
  const envPairingPort = process.env.ADB_WIFI_PAIRING_PORT?.trim();
  const envPairingCode = process.env.ADB_WIFI_PAIRING_CODE?.trim();
  const envConnectIp = process.env.ADB_WIFI_CONNECT_IP?.trim();
  const envConnectPort = process.env.ADB_WIFI_CONNECT_PORT?.trim();

  // Build addresses from granular IP/port env vars.
  const composedPairingAddress = composeAddress(envPairingIp, envPairingPort);
  const composedConnectAddress = composeAddress(envConnectIp, envConnectPort);

  if (!forcePrompt) {
    if (composedPairingAddress || envPairingCode || composedConnectAddress) {
      return {
        pairingAddress: composedPairingAddress,
        pairingCode: envPairingCode,
        connectAddress: composedConnectAddress
      };
    }
  }

  // Allow disabling startup prompt.
  if (process.env.ADB_WIFI_STARTUP_PROMPT === '0' || process.env.ADB_WIFI_STARTUP_PROMPT === 'false') {
    return null;
  }

  const tty = openTtyReadline();
  if (!tty) {
    return null;
  }

  const { rl, input, output } = tty;
  try {
    console.error('\n[SETUP] Android WiFi pairing at startup');
    console.error('[SETUP] Leave empty and press ENTER to skip and continue with USB/already-connected device.');

    const pairingAddress = await askQuestion(rl, '[INPUT] Pairing IP:port (np. 192.168.1.17:39483): ');
    if (!pairingAddress) {
      return null;
    }

    const pairingCode = await askQuestion(rl, '[INPUT] Pairing code (np. 466476): ');
    const connectAddress = await askQuestion(
      rl,
      '[INPUT] Connect IP:port (ENTER = auto mDNS lub ten sam co pairing): '
    );

    return {
      pairingAddress,
      pairingCode: pairingCode || undefined,
      connectAddress: connectAddress || undefined
    };
  } finally {
    rl.close();
    input.close();
    output.close();
  }
}

/**
 * Initialize and verify ADB connection
 */
async function verifyAdbSetup(): Promise<void> {
  const adb = getAdbClient();
  
  // Check if ADB is installed
  const adbInstalled = await adb.verifyAdb();
  if (!adbInstalled) {
    console.error('[ERROR] ADB is not installed or not in PATH');
    console.error('Please install Android SDK and add adb to your PATH');
    process.exit(1);
  }
  
  console.error('[INFO] ADB verified');

  const forcePrompt = isForcedWifiPromptEnabled();
  if (forcePrompt) {
    console.error('[INFO] Forced WiFi setup prompt enabled (--force-wifi-prompt / --wifi-setup / ADB_WIFI_FORCE_PROMPT).');
  }

  // Optional WiFi pairing/connection bootstrap (env or interactive via /dev/tty).
  const startupWifi = await getStartupWifiConfig(forcePrompt);

  if (startupWifi) {
    const { pairingAddress, pairingCode } = startupWifi;
    let connectAddress = startupWifi.connectAddress;

    if (pairingAddress && pairingCode) {
      console.error(`[INFO] Pairing device via WiFi: ${pairingAddress}`);
      const pairResult = await adb.pairWifi(pairingAddress, pairingCode);

      if (pairResult.success) {
        console.error(`[INFO] Pairing successful: ${pairResult.output || 'OK'}`);

        if (!connectAddress) {
          const host = extractHost(pairingAddress);
          const discovered = await adb.discoverWifiConnectEndpoint(host);

          if (discovered) {
            connectAddress = discovered;
            console.error(`[INFO] Auto-discovered connect endpoint: ${connectAddress}`);
          } else {
            connectAddress = pairingAddress;
            console.error('[WARN] Could not auto-discover connect endpoint; using pairing endpoint as fallback.');
          }
        }
      } else {
        console.error(`[WARN] Pairing failed: ${pairResult.error || 'unknown error'}`);
      }
    }

    if (!connectAddress && pairingAddress) {
      connectAddress = pairingAddress;
    }

    if (connectAddress) {
      console.error(`[INFO] Attempting to connect to device via WiFi: ${connectAddress}`);
      const connectResult = await adb.connectWifi(connectAddress);

      if (connectResult.success) {
        console.error(`[INFO] WiFi connection established: ${connectResult.output}`);
        return;
      }

      console.error(`[WARN] WiFi connection failed: ${connectResult.error}`);
      console.error('[INFO] Falling back to USB connection...');
    }
  }
  
  // Check for connected devices (USB or already connected WiFi)
  const device = await adb.getConnectedDevice();
  if (device) {
    console.error(`[INFO] Device connected: ${device.serial} (${device.model || 'unknown model'})`);
    adb.setDevice(device.serial);
  } else {
    console.error('[WARN] No devices connected. Connect a device with USB debugging enabled or configure ADB WiFi startup values.');
  }
}

/**
 * Create and configure the MCP server
 */
function createServer(): Server {
  const server = new Server(
    {
      name: SERVER_NAME,
      version: SERVER_VERSION
    },
    {
      capabilities: {
        tools: {}
      }
    }
  );
  
  // Handle list_tools request
  server.setRequestHandler(ListToolsRequestSchema, async () => {
    const toolDefs = getToolDefinitions();
    
    return {
      tools: toolDefs.map(tool => ({
        name: tool.name,
        description: tool.description,
        inputSchema: tool.inputSchema
      }))
    };
  });
  
  // Handle call_tool request
  server.setRequestHandler(CallToolRequestSchema, async (request) => {
    const { name, arguments: args } = request.params;
    
    try {
      const result = await executeTool(name, args || {});
      
      return {
        content: [
          {
            type: 'text',
            text: JSON.stringify(result, null, 2)
          }
        ]
      };
    } catch (error: unknown) {
      const err = error as { message?: string };
      
      if (err.message?.startsWith('Unknown tool:')) {
        throw new McpError(
          ErrorCode.MethodNotFound,
          `Unknown tool: ${name}`
        );
      }
      
      throw new McpError(
        ErrorCode.InternalError,
        err.message || 'Tool execution failed'
      );
    }
  });
  
  return server;
}

/**
 * Main entry point
 */
async function main(): Promise<void> {
  console.error('='.repeat(50));
  console.error(`${SERVER_NAME} v${SERVER_VERSION}`);
  console.error('Android MCP Server with UIAutomator2 UI Automation');
  console.error('='.repeat(50));
  
  // Verify ADB setup
  await verifyAdbSetup();
  
  // List available tools
  console.error('\n[INFO] Available tools:');
  const availableTools = listTools();
  for (const tool of availableTools) {
    console.error(`  - ${tool.name}`);
  }
  console.error('');
  
  // Create and start the server
  const server = createServer();
  const transport = new StdioServerTransport();
  
  console.error('[INFO] Starting MCP server on stdio...');
  
  await server.connect(transport);
  
  console.error('[INFO] Server connected and ready');
}

// Run the server
main().catch((error) => {
  console.error('[FATAL] Server error:', error);
  process.exit(1);
});
