# AGENTS.md

Notes for AI agents (and humans) working in this repository.

## Architecture

All MCP tools follow a **class-based, object-oriented** convention:

- Each tool is a class implementing the `McpTool` interface (`src/tools/McpTool.ts`).
- **One class per file**, file name = class name (PascalCase), e.g. `DevicesTool.ts` → tool name `adb_devices`.
- Tools are registered centrally in `src/tools/registry.ts` by importing and instantiating each class.
- 82 tools total across three categories:
  - `src/tools/adb/` — 22 ADB tools (shell, install, screenshot, logcat, WiFi, port forwarding, etc.)
  - `src/tools/ui/` — 32 UI tools (click, swipe, getTree, OCR, image matching, clipboard, etc.)
  - `src/tools/pw/` — 28 Playwright/WebView tools (click, eval, React tree, scroll, etc.)

```
src/
├── index.ts                  # MCP server entry point (stdio transport + TCP bridge + admin UI)
├── adb/                      # ADB client (yume-chan/adb), daemon launcher
├── ui/                       # UIAutomator2 bridge, selector engine, XML parser
├── webview/                  # Chrome DevTools Protocol bridge for WebView
├── playwright/               # Playwright controller (CDP-based)
├── tools/                    # All MCP tool implementations
│   ├── McpTool.ts            # Common interface
│   ├── registry.ts           # Central registration
│   ├── invocationContext.ts  # AsyncLocalStorage context for logging
│   ├── toolProgress.ts       # Progress reporting
│   ├── adb/                  # 22 ADB tool classes
│   ├── ui/                   # 32 UI tool classes
│   └── pw/                   # 28 Playwright tool classes
└── types/                    # Type declarations (tesseract.js)

ui/src/
├── App.tsx                   # Root component — wires hooks + components (~600 lines)
├── types.ts                  # Shared types (Snapshot, ActiveSession, SetupPhase, …)
├── i18n/                     # Internationalization (12 languages)
│   ├── index.ts              # Aggregator: UI_STRINGS, t(), detectLocale()
│   ├── types.ts              # Locale, LocaleOption
│   └── ui/                   # UI string bundles (~160 keys × 12 locales, en = source of truth)
├── hooks/                    # React hooks (one file per concern)
│   ├── useSocket.ts          # Socket.io: diagnostic-snapshot, diagnostic-log, connect_error
│   ├── useBootstrap.ts       # /bootstrap fetch (TanStack Query, no-store, retry: false)
│   ├── useWizard.ts          # Wizard state + 5 API handlers + auto-submit/auto-reset effects
│   ├── useSessions.ts        # Session management: stop/restart/disconnect/reconnect/quick-reconnect
│   ├── useConsole.ts         # Console auto-scroll + SimpleBar ref + onConsoleScroll
│   ├── useConnectLookup.ts   # Connect-lookup info alert show/hide/fade animation
│   └── useTools.ts           # Tool expansion state + MD docs fetch (per-locale)
├── components/               # UI components (one component per file, all with JSDoc)
│   ├── Header.tsx            # Title, logo, ADB widget, language/theme selectors, pin
│   ├── InfoSection.tsx       # Manual status alert + setup-completed banner
│   ├── SessionsList.tsx      # Active sessions + quick reconnect form
│   ├── Wizard.tsx            # 4-step wizard (transport → pairing → QR/manual → connect)
│   ├── AgentsList.tsx        # AI agents with status badges and active tools
│   ├── ToolProgress.tsx      # Tool calls history with progress bars and countdown timers
│   ├── ToolsList.tsx         # Collapsible tool list with MD docs, last call, invocation history
│   └── Diagnostics.tsx       # Diagnostics panel: phase, socket, console log with SimpleBar
├── utils/                    # Pure helpers (no React dependency)
│   ├── sessionHelpers.ts     # getSessionDedupKey, normalizeSnapshot
│   ├── logHelpers.ts         # parseLogs, translateUiLogMessage (30+ regex patterns)
│   ├── formatHelpers.ts      # formatTemplate, formatJson, escapeRegex
│   └── phaseHelpers.ts       # getPhaseDisplay, getSocketDisplay, logBadgeColor, levelColor
```

```
electron/
└── launcher.cjs             # Electron main process — sole entry point (spawns server, opens dashboard)
```

## Electron UI

The admin dashboard runs in a dedicated **Electron** desktop app (v43) instead
of the system's default browser. The MCP server (`src/index.ts`) is the main
process — when it starts, it binds an HTTP port for the admin UI, writes that
port to a temp file (`$TMPDIR/android-ui-mcp-server.dashboard-port`), then
spawns the Electron process as a **detached child** (`stdio: 'ignore'`) so it
doesn't interfere with the MCP stdio transport used by AI agents.

Electron's `launcher.cjs` is the sole entry point (set as `main` in
`package.json` by electron-builder's `extraMetadata`). It reads the port file,
creates a `BrowserWindow` pointing at `http://127.0.0.1:{port}/`. All the real
UI logic (React, Ant Design, Socket.io, i18n, tool docs, and the built-in
"Setup Android MCP Server" section) is served by the existing HTTP server.

### Single-instance lock

The MCP server is typically configured in multiple AI clients simultaneously
(Claude Code, Windsurf, Cursor, Devin, etc.). Each client spawns its own MCP
server instance, and each instance calls `launchElectronUI()` which spawns the
Electron binary. Without a single-instance lock, every spawn creates a new
`BrowserWindow` — the user sees N duplicate dashboard windows (one per running
MCP server instance).

`launcher.cjs` uses `app.requestSingleInstanceLock()` to ensure only **one**
dashboard window exists regardless of how many MCP server instances are running.
The first Electron process acquires the lock and opens the window. Subsequent
spawns fail to acquire the lock, trigger the `second-instance` event on the
first process (which focuses the existing window), and quit immediately.

If Electron is not installed (e.g. in CI or headless environments), the server
falls back to opening the default browser via `openUrlInBrowser()`.

### Cold-start loading window

On the first launch after installation (or after an antivirus signature
update), the MCP server can take 30–60 seconds to cold-start on Windows
because Defender scans every unpacked `node_modules` file on first read.
Previously the launcher waited only 15 seconds for the server's port file,
then silently quit — the user clicked the shortcut and "nothing happened".

The launcher now creates the `BrowserWindow` **immediately** and loads a
dark-themed loading page (`staticPageUrl()` with a spinner) via a `data:`
URL. The window is visible from the moment the app starts. Once the server
writes its port file (timeout: `SERVER_START_TIMEOUT_MS = 120000`), the
window navigates to `http://127.0.0.1:{port}/`. If the server fails to
start within the timeout, the window shows an error page instead of
quitting silently.

### `package.json` unpacked from asar

`package.json` is listed in `asarUnpack` alongside `dist/`, `node_modules/`,
etc. Node.js resolves the nearest `package.json` to decide whether a `.js`
file is CommonJS or ESM. Without `package.json` next to the unpacked
`dist/index.js`, every ESM import triggers a slow "reparse as ES module"
fallback (`MODULE_TYPELESS_PACKAGE_JSON` warning), adding tens of seconds
to cold-start time. Unpacking `package.json` eliminates this overhead.

```
npm run electron       # launch Electron standalone (reads port file, connects to running server)
npm start              # start MCP server (auto-spawns Electron UI on startup)
npm run dev            # dev mode (tsx, also spawns Electron)
```

## Build

```
npm run build         # vite build (UI) + tsc (server) + knip + biome:check + trivy-scan (blocking gates)
                       # Uses cross-env WIREIT_LOGGER=metrics — shows each command + timing summary
npm run build:ui      # only build the admin UI bundle
npm run build:wireit  # internal wireit entry point (called by build via cross-env)
npm run clean         # remove dist/ and .wireit/ cache (cross-platform)
npm run knip          # standalone dead-code scan (knip)
npm run biome:check   # lint + format check (errors only, blocking gate)
npm run biome:fix     # auto-fix all safe lint + format issues
npm run biome:lint    # lint only (all severities)
npm run biome:format  # format all files in-place
npm run dev           # dev mode (tsx, no build needed)
npm start             # run compiled server (node dist/index.js)
```

### Wireit build system

The build uses [Wireit](https://github.com/google/wireit) for incremental
caching. Each script in the `wireit` section of `package.json` declares its
`files` (inputs) and `output` (artifacts). Wireit computes a content hash of
all inputs and skips a script if nothing changed since the last successful run.

**Verbose logging**: `npm run build` uses `cross-env WIREIT_LOGGER=metrics` so
every run shows each command being executed plus a timing summary table at the
end. This works cross-platform (Windows, macOS, Linux) without manual env var
setup. The `build` script delegates to `build:wireit` (the actual wireit entry
point) via `cross-env` because wireit requires the script command to be exactly
`"wireit"` when a script is configured in the `wireit` section.

**Cache location**: `.wireit/` in the project root. `npm run clean` removes
both `dist/` and `.wireit/`. Wireit uses **content hashing** (not timestamps),
so `touch` alone won't invalidate the cache — you must actually change file
contents.

**Wireit config audit**: The `files` globs in each wireit task are carefully
scoped to avoid over- or under-invalidation:
- `trivy:scan` tracks `ui/src/**` (not `ui/**`) to avoid re-running when
  `ui/dist/**` changes (which happens on every `build:ui`).
- `biome:check` includes `tests/**/*.ts` so lint errors in tests invalidate
  the cache.
- `build:ui` includes `ui/tsconfig.json` so tsconfig changes trigger a rebuild.
- `dist:*` tasks declare `files` (`electron-builder.yml`, `build/installer.nsh`,
  `assets/icons/**`) and `output` (`release/**`) so wireit can cache them.

## Windows Installer

The Windows NSIS installer (`release/Android UI MCP Server Setup <version>.exe`)
uses a custom page after the install-directory step to let the user choose which
detected MCP clients/IDEs should receive the Android UI MCP Server entry. The
page is implemented in `build/installer.nsh` via the `customPageAfterChangeDir`
macro and uses `nsDialogs` checkboxes. Items that are not installed are shown
unchecked and disabled.

### Visible install details

electron-builder's NSIS template hides per-file progress:
- `common.nsh` sets `ShowInstDetails nevershow` — the details pane is hidden.
- `installSection.nsh` sets `SetDetailsPrint none` — all `DetailPrint` output
  is suppressed during file extraction.

Both are overridden in `build/installer.nsh`:
- `customHeader` (inserted by `installer.nsi` after `common.nsh`) sets
  `ShowInstDetails show` + `AutoCloseWindow false`. The last occurrence of an
  attribute wins, so this overrides the template's `nevershow`.
- `customCheckAppRunning` (the earliest hook inside the install section, before
  file extraction) sets `SetDetailsPrint both`, then prints a header and calls
  the default app-running check (`IS_POWERSHELL_AVAILABLE` + `_CHECK_APP_RUNNING`).
  This re-enables visible `DetailPrint` output for the entire extraction phase.

`Var pid` is declared explicitly because `allowOnlyOneInstallerInstance.nsh`
skips its own `Var pid` when `customCheckAppRunning` is defined. Similarly,
`getProcessInfo.nsh` is included explicitly because the template only includes
it when `customCheckAppRunning` is **not** defined.

### Finish-page launch

`customFinishPage` replaces the default finish page. The template's
`$launchLink` resolves to the bare exe (because `createStartMenuShortcut` is
false, `$newStartMenuLink` never exists). The custom `StartAppFromFinish`
function explicitly uses the Start Menu shortcut created in `customInstall`
(which has the `launcher.cjs` argument baked in), falling back to
`$launchLink` if the shortcut doesn't exist. This ensures the
`ELECTRON_RUN_AS_NODE` guard in `launcher.cjs` fires correctly even if the
env var leaked from the parent process.

Selected clients are written by the `apply` CLI of `dist/setup/index.js` (run in
`ELECTRON_RUN_AS_NODE=1` mode) during the `customInstall` step, after the
application files have been extracted.

Silent per-user install (no GUI, no UAC prompt):

```
"Android UI MCP Server Setup 2.0.0.exe" /S /CURRENTUSER
```

In silent mode the custom MCP client page is skipped, so no IDE configs are
modified automatically. Users can still configure clients later from the
dashboard's "Setup Android MCP Server" section.

### Fast dev builds (5x faster)

The default `dist:win` script uses `electron-builder.yml` with LZMA compression
and code signing (signtool) — produces a ~90 MB installer in ~4 minutes.

For rapid iteration during development, use the fast profile:

```
npm run dist:win:fast
```

This uses `electron-builder.dev.yml` which:
- **`compression: store`** — skips LZMA, writes uncompressed NSIS (~125 MB but 5x faster)
- **`signAndEditExecutable: false`** — skips all 4 signtool calls (exe, elevate.exe, uninstaller, installer)

Build time: **~45s** vs ~240s for the production build. The resulting installer
is fully functional (silent + GUI install, reinstall, uninstall all work) — it's
just larger and unsigned. Use the production `dist:win` for final release builds.

### Automatic uninstall on reinstall

When the installer is run again over an existing installation, **ALL** old
versions are **automatically and silently uninstalled** before any wizard pages
appear. This happens in the `customInit` hook (inside `.onInit`, after
multi-user detection) and uses a multi-layered detection system:

1. **Kill running processes** — `taskkill /F /IM "Android UI MCP Server.exe"`
   ensures the exe is not in use (can't uninstall while running).

2. **Registry check** — pure NSIS (no PowerShell, no external processes that
   could hang) reads `UninstallString` from the known uninstall registry key
   (`UNINSTALL_APP_KEY`, defined by electron-builder from the appId) in three
   registry roots:
   - `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall` (per-user)
   - `HKLM\Software\Microsoft\Windows\CurrentVersion\Uninstall` (per-machine 64-bit)
   - `HKLM\Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall` (per-machine 32-bit)

   The GUID is stable (derived from `appId` in `electron-builder.yml`), so this
   catches all versions of this product. The quoted exe path is parsed from
   `UninstallString` and each uninstaller is run via the `UninstallOneInstance`
   macro.

3. **Filesystem fallback** — after the registry check, the installer checks
   common install paths directly in case the registry is corrupt or the
   uninstaller entry was manually deleted:
   - `$LOCALAPPDATA\Programs\Android UI MCP Server\Uninstall *.exe` (per-user)
   - `$PROGRAMFILES\Android UI MCP Server\Uninstall *.exe` (per-machine 64-bit)
   - `$PROGRAMFILES32\Android UI MCP Server\Uninstall *.exe` (per-machine 32-bit)

Each found uninstaller is:
1. Copied to `$PLUGINSDIR` (it cannot run from its own directory while that
   directory is being deleted).
2. Run with `/S /KEEP_APP_DATA /currentuser|/allusers --updated _?=$instDir`.
   The mode (`/currentuser` vs `/allusers`) is auto-detected from the path
   (`$PROGRAMFILES` → per-machine, else per-user).
3. Waited on via `ExecWait` for completion.

**User data is preserved** during the automatic uninstall:

- `deleteAppDataOnUninstall: false` in `electron-builder.yml` ensures Electron
  app-data directories are not removed.
- The `--updated` flag passed to the uninstaller overrides
  `DELETE_APP_DATA_ON_UNINSTALL` even if it were defined.
- `/KEEP_APP_DATA` flag explicitly tells the uninstaller to preserve app data.
- MCP client configs (Claude, Cursor, Windsurf, etc.) live in the user profile
  (`$APPDATA`, `$PROFILE`), not in the install directory, so they are never
  touched by the uninstaller.

electron-builder's template also calls `uninstallOldVersion` in the install
section (after the directory and MCP-client pages), but by that point the
registry key is already gone (our early uninstall removed it), so the template's
call is a no-op fallback.

## Linting & Formatting (Biome)

The project uses [Biome](https://biomejs.dev/) (v2) as its single toolchain for
linting and formatting — it replaces ESLint and Prettier (neither was previously
configured). Biome is configured in `biome.json` with the **`all`** rule preset
(every stable lint rule enabled) plus the **nursery** group (newest experimental
rules) and the **React** and **Test** domains. CSS-specific rules
(`noImportantStyles`, `noDescendingSpecificity`) are disabled for `*.css` files
since hand-written CSS intentionally uses `!important` and descending specificity.

The build gate (`biome:check` in `npm run build`) runs `biome check --diagnostic-level=error`,
so only **errors** block the build — warnings and infos are visible but non-blocking.

```
npm run biome:check   # blocking gate (errors only) — part of npm run build
npm run biome:fix     # auto-fix all safe issues (format + organize imports + safe lint fixes)
npm run biome:lint    # lint only, all severities (warnings + infos visible)
npm run biome:format  # format all files in-place
```

Configuration highlights (`biome.json`):
- `linter.rules.preset: "all"` — every stable lint rule across all groups
- `nursery.recommended: true` — newest experimental rules
- `domains: { react: "all", test: "all" }` — React + test-specific rules
- Formatter: single quotes, semicolons, 2-space indent, trailing commas, lineWidth 100
- `vcs.useIgnoreFile: true` — respects `.gitignore`
- `complexity.noExcessiveCognitiveComplexity` — warns at complexity > 25

### CPU performance rules (React / TypeScript / Node.js)

The following rules are explicitly configured to keep the project CPU-performant.
Rules at **error** level block the build; rules at **warn** level are visible
but non-blocking (existing violations are being addressed gradually).

**Blocking (error) — zero current violations:**

*Performance group (tree-shaking / bundling / runtime):*
- `performance/noAccumulatingSpread` — spread in `.reduce()` causes O(n²); use `.push()` instead
- `performance/noBarrelFile` — barrel files force the bundler to load all modules, wasting CPU/memory at startup
- `performance/noDynamicNamespaceImportAccess` — dynamic access on `import * as` prevents tree-shaking
- `performance/noReExportAll` — `export *` prevents tree-shaking, loading unnecessary code

*Complexity group (V8 JIT / runtime overhead):*
- `complexity/useArrowFunction` — arrow functions don't create `this` binding → less runtime overhead vs function expressions

*Style group (V8 optimization):*
- `style/useShorthandAssign` — shorthand assignment operators (`+=`, `-=`) are faster than long-form

*Nursery group (V8 JIT / React / DOM / async):*
- `nursery/noComponentHookFactories` — defining components/hooks inside other functions creates a new identity each render → React re-renders everything
- `nursery/noExcessiveNestedCallbacks` — deeply nested callbacks waste CPU stack depth
- `nursery/noLoopFunc` — functions declared inside loops capture variables → CPU/memory overhead per iteration
- `nursery/useDomNodeTextContent` — `.textContent` is faster than `.innerText` (which forces layout reflow)
- `nursery/useExhaustiveSwitchCases` — exhaustive switch statements help V8 JIT optimize branch prediction
- `nursery/useArraySome` — `.some()` short-circuits on first match; verbose `filter().length > 0` iterates all elements
- `nursery/useIncludes` — `.includes()` is V8-optimized vs manual `indexOf() !== -1` or `find()` loops
- `nursery/useMathMinMax` — `Math.min()`/`Math.max()` are native; ternaries for simple comparisons are slower
- `nursery/useDisposables` — disposable objects (streams, connections) not properly disposed waste CPU/resources
- `nursery/noImpliedEval` — `eval()`-like methods (`setTimeout("string")`) prevent V8 optimization of the entire scope
- `nursery/noMisusedPromises` — Promises passed where void/sync functions are expected waste CPU on unnecessary microtasks

**Non-blocking (warn) — existing violations being addressed:**

*Performance group:*
- `performance/noAwaitInLoops` — serializes async operations, kills event loop throughput (52 violations — some intentional in ADB polling)
- `performance/noDelete` — `delete` prevents V8 hidden class optimizations, CPU deopt (4 violations)
- `performance/noJsxPropsBind` — `.bind()`/arrow functions in JSX props create new function each render → React re-render CPU waste (58 violations)
- `performance/noNamespaceImport` — `import * as` prevents tree-shaking (28 violations — common in Node.js `fs`/`path` imports)
- `performance/useTopLevelRegex` — regex compilation is CPU-expensive; literals should be hoisted to module scope (249 violations)

*Complexity group (V8 JIT hints):*
- `complexity/noForEach` — chained `forEach`+`filter`+`map` = multiple iterations; prefer `for...of` (1 violation)
- `complexity/useOptionalChain` — optional chaining (`?.`) is V8-optimized vs manual `&&` checks (16 violations)
- `complexity/noBannedTypes` — banned types (`Function`, `Object`) prevent V8 type specialization (2 violations)
- `complexity/useLiteralKeys` — computed property access with string literals is slower than dot notation (6 violations)
- `complexity/noUselessFragments` — useless `<></>` fragments create extra React elements → CPU waste in reconciliation (1 violation)
- `complexity/noUselessCatch` — empty `catch` blocks add try/catch overhead without handling (1 violation)
- `complexity/useIndexOf` — `.indexOf()` is faster than `.findIndex()` for simple value checks (1 violation)

*Suspicious group (V8 deopt / React re-render):*
- `suspicious/noLeakedRender` — leaked render values cause unnecessary React re-renders (15 violations)
- `suspicious/noGlobalIsNan` — global `isNaN()` does type coercion; `Number.isNaN()` is faster (1 violation)

*Style group (V8 optimization):*
- `style/noNonNullAssertion` — non-null assertions (`!`) prevent V8 from optimizing null checks (25 violations)
- `style/useTemplate` — template literals are better optimized by V8 than string concatenation (4 violations)
- `style/useNodejsImportProtocol` — `node:` protocol imports are faster (skips module resolution) (30 violations)

*Nursery group (async / DOM):*
- `nursery/useDomQuerySelector` — `querySelector` is faster than `getElementById`/`getElementsByClassName` (6 violations)
- `nursery/useAwaitThenable` — `await` on non-Promise values wastes a microtask (27 violations)
- `nursery/noFloatingPromises` — unhandled Promises waste CPU and can silently swallow errors (3 violations)
- `nursery/noBaseToString` — default `[object Object]` toString is CPU-wasteful and hides bugs (18 violations)

## Security (Trivy CVE scan)

The project uses [`@b2bc-devkit/trivy-scan`](https://github.com/b2bc-devkit/trivy-scan)
to run [Aqua Security's Trivy](https://aquasecurity.github.io/trivy/) vulnerability
scanner. `trivy-scan` is a transparent wrapper that downloads the official Trivy
binary for your OS/CPU on first use, verifies its SHA-256 checksum, caches it in
your user cache directory, and forwards all arguments to the real `trivy` binary.
No Docker, no package manager, no manual installation is required.

The scan focuses on HIGH and CRITICAL severity vulnerabilities that have a known
fix (`--ignore-unfixed` filters out CVEs with no available patch).

```
npm run trivy:scan  # scan for HIGH/CRITICAL CVEs (table output); configured via trivy.yaml
```

Use `TRIVY_SCAN_VERSION=pinned` for deterministic, offline-safe CI runs.

In CI (`.github/workflows/ci.yml`), the `test` job runs the full Wireit build
which includes `trivy:scan` as a blocking gate, and a separate
`security-reports` job generates JSON + HTML reports as artifacts (30-day
retention).

## Dead code analysis (Knip)

The project uses [Knip](https://knip.dev/) to detect unused files, exports,
dependencies, and types. Knip runs as a **blocking step** in `npm run build`
(after `tsc`), so any dead code (unused exports, unused files, unused
dependencies) will fail the build both locally and in CI.

```
npm run knip              # standalone scan (exit code 1 if issues found)
npx knip --no-exit-code   # report without exit code
```

Configuration lives in `knip.json`. Entry points: `scripts/*.mjs`,
`ui/src/App.tsx`, `tests/**/*.test.ts` (knip auto-detects `src/index.ts` and
`ui/src/main.tsx` from `package.json`/`tsconfig.json`).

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
`npm ci && npm run build && npm run test:coverage`. A separate `security-scan` job
runs Trivy in parallel and fails on HIGH/CRITICAL CVEs.
