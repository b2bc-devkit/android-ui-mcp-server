import { type ChildProcessWithoutNullStreams, spawn } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { expect, test } from '@playwright/test';
import { getDiscovery } from './helpers.js';

/// Find the `android-mcp-proxy` binary (built by `npm run build:rust`).
function findProxyBinary(): string {
  const candidates = [
    path.resolve('target', 'release', 'android-mcp-proxy'),
    path.resolve('target', 'release', 'android-mcp-proxy.exe'),
    path.resolve('target', 'debug', 'android-mcp-proxy'),
    path.resolve('target', 'debug', 'android-mcp-proxy.exe'),
  ];
  for (const candidate of candidates) {
    if (fs.existsSync(candidate)) return candidate;
  }
  throw new Error('android-mcp-proxy binary not found. Build it with `npm run build:rust` first.');
}

interface McpResponse {
  jsonrpc: '2.0';
  id: number;
  result?: Record<string, unknown>;
  error?: { code: number; message: string };
}

/// Spawn `android-mcp-proxy`, send JSON-RPC requests over stdio (exactly
/// like a real AI client — Claude Code, Cursor, Windsurf), and collect
/// responses. The proxy reads the discovery file, authenticates with the
/// Tauri host's TCP listener, and bridges stdio ↔ TCP.
function runProxySession(
  requests: Array<{ jsonrpc: '2.0'; id: number; method: string; params?: Record<string, unknown> }>,
  timeoutMs = 15_000,
): Promise<McpResponse[]> {
  return new Promise((resolve, reject) => {
    const binary = findProxyBinary();
    const proxy = spawn(binary, [], {
      env: { ...process.env, RUST_LOG: 'warn' },
      stdio: ['pipe', 'pipe', 'pipe'],
    }) as ChildProcessWithoutNullStreams;

    const responses: McpResponse[] = [];
    let stdoutBuffer = '';
    let stderrBuffer = '';
    let settled = false;

    const timeout = setTimeout(() => {
      if (settled) return;
      settled = true;
      proxy.kill('SIGKILL');
      reject(new Error(`Proxy session timed out after ${timeoutMs}ms. stderr: ${stderrBuffer}`));
    }, timeoutMs);

    proxy.stdout.setEncoding('utf8');
    proxy.stdout.on('data', (chunk: string) => {
      stdoutBuffer += chunk;
      const lines = stdoutBuffer.split('\n');
      stdoutBuffer = lines.pop() ?? '';
      for (const line of lines) {
        const trimmed = line.trim();
        if (!trimmed) continue;
        try {
          const response = JSON.parse(trimmed) as McpResponse;
          responses.push(response);
          if (responses.length === requests.length) {
            settled = true;
            clearTimeout(timeout);
            proxy.stdin.end();
            resolve(responses);
            return;
          }
        } catch {
          // Ignore non-JSON lines (e.g. RUST_LOG output on stderr, not stdout).
        }
      }
    });

    proxy.stderr.setEncoding('utf8');
    proxy.stderr.on('data', (chunk: string) => {
      stderrBuffer += chunk;
    });

    proxy.on('error', (error) => {
      if (settled) return;
      settled = true;
      clearTimeout(timeout);
      reject(new Error(`Failed to spawn proxy: ${error.message}`));
    });

    proxy.on('close', (code) => {
      if (settled) return;
      settled = true;
      clearTimeout(timeout);
      if (responses.length === requests.length) {
        resolve(responses);
      } else {
        reject(
          new Error(
            `Proxy exited with code ${code} before all responses arrived (got ${responses.length}/${requests.length}). stderr: ${stderrBuffer}`,
          ),
        );
      }
    });

    // Send all requests upfront — the proxy forwards them to the Tauri host
    // after the authenticated TCP handshake completes.
    for (const request of requests) {
      proxy.stdin.write(`${JSON.stringify(request)}\n`);
    }
  });
}

test.describe('Proxy stdio smoke test (full AI-client flow)', () => {
  test('proxy connects to Tauri host and performs MCP initialize + tools/list', async () => {
    const responses = await runProxySession([
      {
        jsonrpc: '2.0',
        id: 1,
        method: 'initialize',
        params: {
          protocolVersion: '2024-11-05',
          clientInfo: { name: 'smoke-test', version: '1.0.0' },
        },
      },
      { jsonrpc: '2.0', id: 2, method: 'tools/list' },
    ]);

    expect(responses).toHaveLength(2);

    const init = responses[0];
    expect(init.id).toBe(1);
    expect(init.error).toBeUndefined();
    const initResult = init.result as Record<string, unknown>;
    expect(initResult.protocolVersion).toBe('2024-11-05');
    expect((initResult.serverInfo as Record<string, string>).name).toBe('android-ui-mcp-server');

    const tools = responses[1];
    expect(tools.id).toBe(2);
    expect(tools.error).toBeUndefined();
    const toolsResult = tools.result as { tools: Array<Record<string, unknown>> };
    expect(toolsResult.tools.length).toBe(82);
  });

  test('proxy forwards tools/call and returns result', async () => {
    const responses = await runProxySession([
      {
        jsonrpc: '2.0',
        id: 1,
        method: 'initialize',
        params: {
          protocolVersion: '2024-11-05',
          clientInfo: { name: 'smoke-test-call' },
        },
      },
      {
        jsonrpc: '2.0',
        id: 2,
        method: 'tools/call',
        params: { name: 'adb_devices', arguments: {} },
      },
    ]);

    expect(responses).toHaveLength(2);
    const call = responses[1];
    expect(call.id).toBe(2);
    expect(call.error).toBeUndefined();
    const callResult = call.result as { content: Array<{ text: string }> };
    expect(Array.isArray(callResult.content)).toBe(true);
    const output = JSON.parse(callResult.content[0].text) as { success: boolean };
    expect(typeof output.success).toBe('boolean');
  });

  test('proxy exits cleanly on stdin EOF (half-close)', async () => {
    const binary = findProxyBinary();
    const proxy = spawn(binary, [], {
      env: { ...process.env, RUST_LOG: 'warn' },
      stdio: ['pipe', 'pipe', 'pipe'],
    }) as ChildProcessWithoutNullStreams;

    // Send initialize, then close stdin — proxy should deliver the response
    // and exit cleanly (matching the real shim's half-close behavior).
    const responsePromise = new Promise<McpResponse>((resolve, reject) => {
      const timeout = setTimeout(() => {
        proxy.kill('SIGKILL');
        reject(new Error('Proxy did not exit within 10s of stdin EOF'));
      }, 10_000);

      let buffer = '';
      proxy.stdout.setEncoding('utf8');
      proxy.stdout.on('data', (chunk: string) => {
        buffer += chunk;
        const lines = buffer.split('\n');
        buffer = lines.pop() ?? '';
        for (const line of lines) {
          const trimmed = line.trim();
          if (!trimmed) continue;
          try {
            const response = JSON.parse(trimmed) as McpResponse;
            clearTimeout(timeout);
            resolve(response);
            return;
          } catch {
            // ignore
          }
        }
      });

      proxy.on('close', (code) => {
        clearTimeout(timeout);
        if (code !== 0) {
          reject(new Error(`Proxy exited with code ${code} before responding`));
        }
      });

      proxy.on('error', (error) => {
        clearTimeout(timeout);
        reject(new Error(`Proxy error: ${error.message}`));
      });
    });

    proxy.stdin.write(
      `${JSON.stringify({
        jsonrpc: '2.0',
        id: 1,
        method: 'initialize',
        params: {
          protocolVersion: '2024-11-05',
          clientInfo: { name: 'eof-test' },
        },
      })}\n`,
    );
    proxy.stdin.end();

    const response = await responsePromise;
    expect(response.id).toBe(1);
    expect(response.error).toBeUndefined();
  });

  test('proxy returns method not found for unknown methods', async () => {
    const responses = await runProxySession([
      {
        jsonrpc: '2.0',
        id: 1,
        method: 'initialize',
        params: {
          protocolVersion: '2024-11-05',
          clientInfo: { name: 'unknown-method-test' },
        },
      },
      { jsonrpc: '2.0', id: 2, method: 'nonexistent/method' },
    ]);

    expect(responses).toHaveLength(2);
    const errorResponse = responses[1];
    expect(errorResponse.id).toBe(2);
    expect(errorResponse.error).toBeDefined();
    expect(errorResponse.error?.code).toBe(-32601); // method not found
  });
});
