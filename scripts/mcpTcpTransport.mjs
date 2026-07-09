/**
 * A minimal MCP `Transport` (see @modelcontextprotocol/sdk/shared/transport.js)
 * implementation backed by a plain TCP socket, speaking the newline-delimited
 * JSON-RPC 2.0 framing implemented by the MCP TCP bridge in src/index.ts
 * (`startMcpTcpServerIfConfigured`): one JSON object per line, `\n`-terminated.
 *
 * This lets a real @modelcontextprotocol/sdk `Client` attach to an
 * *already-running* server instance from an external process (unlike stdio,
 * which only works between a process and a child it directly spawned), so
 * its tool calls show up live in that same server's admin UI.
 */

import net from 'node:net';

export class TcpLineTransport {
  constructor({ host = '127.0.0.1', port, connectTimeoutMs = 10000 } = {}) {
    if (!port) {
      throw new Error('TcpLineTransport requires a port');
    }
    this.host = host;
    this.port = port;
    this.connectTimeoutMs = connectTimeoutMs;
    this.socket = null;
    this.buffer = '';

    // Populated by the SDK Client/Protocol before start() is called.
    this.onmessage = undefined;
    this.onclose = undefined;
    this.onerror = undefined;
  }

  async start() {
    if (this.socket) return;

    await new Promise((resolve, reject) => {
      const socket = net.createConnection({ host: this.host, port: this.port });

      const timer = setTimeout(() => {
        socket.destroy();
        reject(new Error(`Timed out connecting to MCP TCP bridge at ${this.host}:${this.port}`));
      }, this.connectTimeoutMs);

      socket.once('connect', () => {
        clearTimeout(timer);
        socket.setEncoding('utf8');
        this.socket = socket;
        resolve();
      });

      socket.once('error', (error) => {
        clearTimeout(timer);
        reject(error);
      });
    });

    this.socket.on('data', (chunk) => {
      this.buffer += chunk;

      let newlineIndex = this.buffer.indexOf('\n');
      while (newlineIndex !== -1) {
        const rawLine = this.buffer.slice(0, newlineIndex).trim();
        this.buffer = this.buffer.slice(newlineIndex + 1);
        if (!rawLine) {
          newlineIndex = this.buffer.indexOf('\n');
          continue;
        }

        try {
          const message = JSON.parse(rawLine);
          this.onmessage?.(message);
        } catch (error) {
          // biome-ignore lint/nursery/noBaseToString: String() on unknown error is intentional
          this.onerror?.(error instanceof Error ? error : new Error(String(error)));
        }
        newlineIndex = this.buffer.indexOf('\n');
      }
    });

    this.socket.on('close', () => {
      this.onclose?.();
    });

    this.socket.on('error', (error) => {
      this.onerror?.(error);
    });
  }

  async send(message) {
    if (!this.socket) {
      throw new Error('TcpLineTransport: cannot send before start()');
    }

    await new Promise((resolve, reject) => {
      this.socket.write(`${JSON.stringify(message)}\n`, (error) => {
        if (error) reject(error);
        else resolve();
      });
    });
  }

  async close() {
    const socket = this.socket;
    this.socket = null;
    if (socket && !socket.destroyed) {
      socket.destroy();
    }
  }
}

/**
 * Quick, side-effect-free liveness probe: true if something answers on
 * host:port and looks like our JSON-RPC bridge (responds to `initialize`).
 */
export async function probeMcpTcpBridge({ host = '127.0.0.1', port, timeoutMs = 2000 } = {}) {
  return new Promise((resolve) => {
    const socket = net.createConnection({ host, port });
    let settled = false;
    const finish = (ok) => {
      if (settled) return;
      settled = true;
      clearTimeout(timer);
      socket.destroy();
      resolve(ok);
    };

    const timer = setTimeout(() => finish(false), timeoutMs);

    socket.once('error', () => finish(false));
    socket.once('connect', () => {
      socket.setEncoding('utf8');
      socket.write(
        `${JSON.stringify({ jsonrpc: '2.0', id: 'probe', method: 'initialize', params: {} })}\n`,
      );
    });
    socket.on('data', (chunk) => {
      finish(chunk.includes('"jsonrpc"'));
    });
  });
}
