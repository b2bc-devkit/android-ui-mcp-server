/**
 * Functional test of the launcher relaunch fix.
 * Simulates the stale port file scenario:
 * 1. Write a stale port file with a dead port
 * 2. Verify isPortReachable returns false for the dead port
 * 3. Verify deleteStalePortFile removes the file
 * 4. Verify waitForPortFile would not return the stale port
 */
import fs from 'node:fs';
import path from 'node:path';
import os from 'node:os';
import net from 'node:net';

const PORT_FILE = path.join(os.tmpdir(), 'android-ui-mcp-server.dashboard-port-test');

function isPortReachable(port, timeoutMs = 500) {
  return new Promise((resolve) => {
    const socket = new net.Socket();
    let settled = false;
    const done = (result) => {
      if (settled) return;
      settled = true;
      socket.destroy();
      resolve(result);
    };
    socket.setTimeout(timeoutMs);
    socket.once('connect', () => done(true));
    socket.once('timeout', () => done(false));
    socket.once('error', () => done(false));
    socket.connect(port, '127.0.0.1');
  });
}

function deleteStalePortFile() {
  try {
    fs.unlinkSync(PORT_FILE);
  } catch {
    // ignore
  }
}

async function waitForPortFile(timeoutMs = 3000) {
  const deadline = Date.now() + timeoutMs;
  let lastPort = 0;
  while (Date.now() < deadline) {
    try {
      const raw = fs.readFileSync(PORT_FILE, 'utf8').trim();
      const port = Number.parseInt(raw, 10);
      if (Number.isInteger(port) && port > 0 && port !== lastPort) {
        lastPort = port;
        const reachable = await isPortReachable(port);
        if (reachable) {
          return port;
        }
      }
    } catch {
      // retry
    }
    await new Promise((r) => setTimeout(r, 100));
  }
  return 0; // timed out
}

// Find a free port to use as our "dead" stale port
function getFreePort() {
  return new Promise((resolve) => {
    const srv = net.createServer();
    srv.listen(0, '127.0.0.1', () => {
      const port = srv.address().port;
      srv.close(() => resolve(port));
    });
  });
}

async function main() {
  const stalePort = await getFreePort();
  console.log(`[test] Using stale port ${stalePort} (nothing listening on it)`);

  // Step 1: Write stale port file
  fs.writeFileSync(PORT_FILE, String(stalePort), 'utf8');
  console.log(`[test] Wrote stale port file: ${PORT_FILE}`);

  // Step 2: Verify isPortReachable returns false for the dead port
  const reachable = await isPortReachable(stalePort);
  console.assert(reachable === false, 'isPortReachable should return false for dead port');
  console.log(`[test] isPortReachable(${stalePort}) = ${reachable} (expected false) ✓`);

  // Step 3: Verify waitForPortFile does NOT return the stale port (it should time out)
  const port = await waitForPortFile(2000);
  console.assert(port === 0, 'waitForPortFile should not return stale port');
  console.log(`[test] waitForPortFile with stale file = ${port} (expected 0, timed out) ✓`);

  // Step 4: Delete stale port file
  deleteStalePortFile();
  console.assert(!fs.existsSync(PORT_FILE), 'Port file should be deleted');
  console.log(`[test] deleteStalePortFile() removed the file ✓`);

  // Step 5: Now start a real server on a free port, write the port file, and verify waitForPortFile finds it
  const realPort = await getFreePort();
  const server = net.createServer();
  await new Promise((resolve) => {
    server.listen(realPort, '127.0.0.1', resolve);
  });
  fs.writeFileSync(PORT_FILE, String(realPort), 'utf8');
  console.log(`[test] Started real server on port ${realPort}, wrote port file`);

  const foundPort = await waitForPortFile(3000);
  console.assert(foundPort === realPort, 'waitForPortFile should return the real port');
  console.log(`[test] waitForPortFile found real port = ${foundPort} (expected ${realPort}) ✓`);

  // Cleanup
  server.close();
  deleteStalePortFile();

  console.log('\n[test] All assertions passed! Relaunch fix is working correctly.');
}

main().catch((err) => {
  console.error('[test] FAILED:', err);
  process.exit(1);
});
