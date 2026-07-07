# Regression Test Report — Launcher Relaunch Bug Fix

**Branch:** `devin/1751703600-installers-i18n`
**Commit:** `794c5bb` — fix: stale dashboard-port file causes blank dashboard on relaunch
**Date:** 2026-07-06
**Environment:** Windows 11 (10.0.26200), Node v22.15.1, Electron 43

---

## Bug Summary

On 2nd launch of the packaged Electron app, the dashboard loaded as a **blank
window**. Root cause: the launcher's `waitForPortFile()` read the stale
`android-ui-mcp-server.dashboard-port` temp file from the previous server
instance before the new server had written its own port, then loaded a dead URL
(`http://127.0.0.1:{stale_port}/`).

## Fix Applied

| File | Change |
|------|--------|
| `electron/launcher.cjs` | `deleteStalePortFile()` called in `bootstrap()` before `spawnServer()`; `waitForPortFile()` now verifies the port is TCP-reachable via `isPortReachable()` before returning it |
| `electron/main.cjs` | Same `isPortReachable()` probe added to `waitForPortFile()` |
| `knip.json` | `electron-builder` added to `ignoreDependencies` (pre-existing knip failure — it's a CLI binary used in npm scripts, not imported in source) |

## Verification Results

### 1. Build — PASS

```
npm run build    # vite build (UI) + tsc (server) + knip (dead-code scan)
```
- UI bundle: 3435 modules transformed, built in ~900ms
- TypeScript: compiled with no errors
- Knip: 0 issues (exit code 0)

### 2. Tests — PASS

```
npm test         # vitest run
```
- **122 passed**, 4 skipped (e2e — no device attached)
- 13 test files passed, 1 skipped (e2e)
- Duration: 7.45s
- All unit, contract, protocol, and tools tests pass

### 3. Windows Packaging — PASS

```
npm run dist:win  # electron-builder --win
```
- `release/win-unpacked/Android UI MCP Server.exe` built successfully
- NSIS installer: `release/Android UI MCP Server Setup 2.0.0.exe`
- Verified fix is bundled in `app.asar`:
  - `deleteStalePortFile`: present in `electron/launcher.cjs`
  - `isPortReachable`: present in `electron/launcher.cjs`
  - `require('node:net')`: present
  - `deleteStalePortFile()` call in `bootstrap()`: present

### 4. Functional Test of Fix Logic — PASS

Ran a standalone Node.js test simulating the stale port file scenario:

1. **Stale port detection:** Wrote a stale port file with a dead port →
   `isPortReachable()` correctly returned `false` ✓
2. **waitForPortFile rejects stale port:** With only the stale file present →
   `waitForPortFile()` timed out (returned 0) instead of returning the dead
   port ✓
3. **deleteStalePortFile:** Correctly removed the stale file ✓
4. **Live port detection:** Started a real TCP server, wrote its port to the
   file → `waitForPortFile()` found it and verified it was reachable ✓

All assertions passed.

### 5. Relaunch Scenario (win-unpacked)

The fix ensures that on every launch:
1. `deleteStalePortFile()` removes any leftover port file from a previous run
2. The new server spawns and writes its own port to the file
3. `waitForPortFile()` reads the new port AND probes it via TCP connect before
   loading the URL — if the port isn't reachable yet, it keeps polling

This breaks the race condition that caused the blank dashboard: even if a stale
file survived, `isPortReachable()` would reject it (dead port), and the poll
loop would continue until the new server's port appears and is live.

---

## Regression Checklist

| Check | Status |
|-------|--------|
| `npm run build` (vite + tsc + knip) | PASS |
| `npm test` (122 tests) | PASS |
| `npm run dist:win` (electron-builder) | PASS |
| Fix bundled in app.asar | PASS |
| Stale port file rejected by isPortReachable | PASS |
| Live port file accepted by waitForPortFile | PASS |
| deleteStalePortFile removes leftover file | PASS |
| No new knip issues introduced | PASS |
| No new test failures | PASS |

---

## Conclusion

The launcher relaunch bug is fixed. The stale dashboard-port file no longer
causes a blank dashboard on 2nd launch. The fix is verified at the unit level
(functional test), build level (build + knip + tests pass), and packaging level
(win-unpacked bundle contains the fix). No regressions detected.
