# AGENTS.md

Notes for AI agents (and humans) working in this repository.

## Build

```
npm run build       # tsc typecheck + emit, plus the admin UI (vite build)
npm run build:ui    # only build the admin UI bundle
```

## Tests

The project uses [Vitest](https://vitest.dev/). Most of the suite mocks the ADB,
UIAutomator2, Chrome DevTools/WebView, and Playwright-controller boundaries — see
`tests/contract/allToolsSmoke.test.ts` for the shared mocking strategy — so it runs
anywhere, including CI, without a device attached. `tests/e2e/realDevice.test.ts` is the
exception: it talks to a real ADB target for real (no mocking) and is skipped
automatically unless `MCP_TEST_SERIAL` (or `ANDROID_SERIAL`) is set.

```
npm test             # run the full test suite once (vitest run); real-device e2e tests
                      # are skipped unless MCP_TEST_SERIAL/ANDROID_SERIAL is set
npm run test:watch   # watch mode
npm run test:coverage
npm run test:emulator  # select a connected Android emulator, then run the full suite
                        # against it for real (including tests/e2e)
npm run test:device    # select a connected real device (USB or ADB-over-Wi-Fi), then
                        # run the full suite against it for real (including tests/e2e)
```

`test:device` (see `scripts/run-tests-on-target.mjs`) queries `adb devices` and picks a
matching online real device (failing fast with a clear error if none is connected).

`test:emulator` always targets one dedicated, predictable AVD named `mcp_test_avd` (see
`scripts/ensureEmulator.mjs`), fully automatically:
- If it's already running, it's reused as-is (fast path).
- If it exists but isn't running, it's booted headlessly (`-no-window -no-audio`).
- If it doesn't exist yet, it's created from whatever Android system image is already
  installed in the SDK (or, if none is installed, one is downloaded via `sdkmanager`).
- If the SDK's cmdline-tools (`avdmanager`/`sdkmanager`) aren't installed at all, they're
  downloaded and installed automatically too (scraped from developer.android.com, since
  the download URL's version number changes over time).

Override the name/timeout/system-image via `MCP_EMULATOR_AVD_NAME`,
`MCP_EMULATOR_BOOT_TIMEOUT_MS`, `MCP_EMULATOR_SYSTEM_IMAGE`. Requires `ANDROID_SDK_ROOT`/
`ANDROID_HOME` (or the SDK in its default per-OS location) and the "emulator" SDK package;
if `JAVA_HOME` points at a JDK older than 17 (common when juggling multiple JDKs),
it's ignored in favor of PATH's `java` when invoking avdmanager/sdkmanager.

Both flows export the selected serial as `ANDROID_SERIAL`/`MCP_TEST_SERIAL` and then run
`npm test`. With that env var set, `tests/e2e/realDevice.test.ts` activates and genuinely
exercises `adb_devices`, `ui_getDeviceInfo`, `ui_getTree`, and `ui_pressKey` against the
selected device/emulator (all read-only/non-destructive). The same two flows are available
as VS Code tasks: **MCP: Run Tests on Emulator** and **MCP: Run Test on Android Device**.

### Real MCP test agent (visible in the admin UI)

After the vitest suite above, `test:emulator`/`test:device` also run
`scripts/testAgent.mjs` against the same target. Unlike `tests/e2e/realDevice.test.ts`
(which imports tool implementations directly), this connects a genuine
`@modelcontextprotocol/sdk` `Client` to the MCP server's TCP JSON-RPC bridge
(`MCP_PORT`, default `7333`) and drives every registered tool through the real protocol
with best-effort synthesized arguments, tagged with a distinct agent identity
(`Test Agent (Emulator/Urządzenie <serial>)`). Because it attaches to the TCP bridge
rather than spawning its own server over stdio, its invocations show up live in the
admin UI of whichever server instance is already running (the "Agenci"/"Narzędzia"
panels) — attaching over stdio isn't possible here since stdio only works between a
process and a child it directly spawned, not to an already-running external process.

- If no MCP server answers on `127.0.0.1:$MCP_PORT` yet, it is started automatically
  (building the project first via `npm run build` if `dist/index.js` is missing).
- Most tools are expected to genuinely succeed (device/app queries, screenshots, UI
  tree/element inspection, ...); tools needing very specific context (an open WebView,
  a matching UI element, ...) are expected to fail cleanly — the goal is that every
  tool was really invoked, not that all of them succeed.
- Package-lifecycle tools (`adb_install`, `adb_clearAppData`, `adb_uninstall`, and
  anything else needing a `packageName`, e.g. `adb_getAppInfo`/`adb_setPermission`) are
  run for real too, but always against a throwaway, dedicated test APK built on the fly
  by `scripts/ensureTestApk.mjs` (package `com.mcp.testagent.dummy`) — never against a
  real, user-installed app. `adb_install` runs first, everything else that needs a
  `packageName` uses that test app, and `adb_clearAppData`/`adb_uninstall` run last to
  tear it back down. Building the APK requires Android build-tools + a platform
  `android.jar` (auto-installed via `sdkmanager` if missing, same as the emulator system
  image above) and a JDK for `keytool`; if that tooling can't be found, those specific
  tools are skipped (logged) rather than failing the whole run.
- `adb_wifi_disconnect` is run for real too (there's no way to sandbox it against a
  test app), but always dead last, since it may drop the ADB-over-WiFi link the rest of
  the sweep depends on.
- Run it standalone with `npm run test:agent -- <emulator|device> <serial>` (or set
  `MCP_TEST_TARGET`/`MCP_TEST_SERIAL`/`ANDROID_SERIAL`).

Test layout:
- `tests/unit/` — pure logic (XML/UI-tree parsing, selector resolution, ADB helper parsing functions).
- `tests/contract/` — validates every registered MCP tool's schema/name/description, plus a
  generic smoke test that calls every tool with mocked I/O to catch crashes/hangs.
- `tests/protocol/` — spins up a real `@modelcontextprotocol/sdk` `Server`/`Client` pair over
  `InMemoryTransport`, mirroring the wiring in `src/index.ts`'s `createServer()`, to verify
  `tools/list` and `tools/call` behave correctly end-to-end.
- `tests/tools/` — targeted executor tests per tool category (adb/ui/pw) with mocked dependencies.
- `tests/e2e/` — genuine, unmocked tests against a real ADB target; skipped unless
  `MCP_TEST_SERIAL`/`ANDROID_SERIAL` is set (see `npm run test:emulator`/`test:device` above).

There is no GitHub Actions e2e workflow: GitHub-hosted runners can't reliably run the
Android emulator, and there's no real device attached in CI. Real-device/emulator testing
is a local-only, developer-driven flow via the commands/tasks above.

## CI

`.github/workflows/ci.yml` runs on push/PR to `main`, on both `ubuntu-latest` and
`windows-latest` (the project has Windows-specific ADB fallback code), and runs
`npm ci && npm run build && npm run test:coverage`.
