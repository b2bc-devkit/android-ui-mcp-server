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
