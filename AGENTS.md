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

```
installer/                    # Custom Tauri/Rust Windows installer
├── src/                      # React frontend — 5-step wizard (welcome → MCP clients → path → progress → finish)
│   ├── App.tsx               # Wizard component with step state management
│   └── styles.css            # Dark theme CSS
└── src-tauri/
    ├── Cargo.toml            # Rust deps (tauri, zip, winreg, sha2, reqwest for online)
    ├── tauri.conf.json       # Tauri config (window, CSP, resources)
    └── src/
        ├── main.rs           # Entry point — --uninstall flag check, else launches GUI
        ├── lib.rs            # Tauri app builder + command handlers
        ├── detect.rs         # Kill running instances + find/uninstall old versions
        ├── extract.rs        # Zip extraction with progress events (include_bytes! for offline)
        ├── mcp_clients.rs    # Detect 10 MCP clients (Claude, Cursor, Windsurf, etc.)
        ├── shortcuts.rs      # Create Desktop + Start Menu .lnk shortcuts
        ├── registry.rs       # Write/remove uninstall registry entries
        ├── setup_runner.rs   # Run dist/setup/index.js in ELECTRON_RUN_AS_NODE mode
        ├── install.rs        # Main install orchestration
        ├── uninstall.rs      # Uninstaller logic (--uninstall --silent)
        └── download.rs       # Online variant: download zip from GitHub Releases
```

## Electron UI

The admin dashboard runs in a dedicated **Electron** desktop app (v43) instead
of the system's default browser. The MCP server (`src/index.ts`) is the main
process — when it starts, it binds an HTTP port for the admin UI, writes that
port to a temp file (`$TMPDIR/android-ui-mcp-server.dashboard-port`), then
spawns the Electron process as a **detached child** (`stdio: 'ignore'`) so it
doesn't interfere with the MCP stdio transport used by AI agents.

Electron's `launcher.cjs` is the sole entry point (set as `main` by
`scripts/packageElectron.mjs`). It reads the port file,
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

### Windows installer build

```
npm run dist:tauri:offline    # full offline installer (~177 MB, embedded zip)
npm run dist:tauri:online     # online installer (~5 MB, downloads zip at runtime)
npm run dist:tauri:fast       # fast dev build (debug profile)
npm run package:electron      # package Electron app without installer
npm run package:compress      # compress packaged app to zip (store)
npm run package:compress:prod # compress with deflate level 9
```

See the [Windows Installer](#windows-installer) section below for details.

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

## Windows Installer

The Windows installer is a custom **Tauri/Rust** application. It lives in
`installer/` and produces a standalone `.exe` that serves as both
the installer and the uninstaller (via `--uninstall` flag).

```
release/Android-UI-MCP-Server-Setup-<version>.exe   (~177 MB, offline)
```

### Architecture

The installer is a Tauri v2 app with a React frontend and Rust backend:

```
installer/
├── package.json              # Frontend deps (react, @tauri-apps/api, vite)
├── vite.config.ts            # Vite config (port 1420, esnext target)
├── tsconfig.json             # TypeScript config for frontend
├── index.html                # HTML entry point
├── src/                      # React frontend (wizard UI)
│   ├── main.tsx              # React root
│   ├── App.tsx               # 5-step wizard: welcome → MCP clients → path → progress → finish
│   └── styles.css            # Dark theme CSS
└── src-tauri/
    ├── Cargo.toml            # Rust deps (tauri, zip, winreg, sha2, reqwest for online)
    ├── tauri.conf.json       # Tauri config (window size, CSP, resources)
    ├── build.rs              # Tauri build script
    ├── capabilities/         # Tauri v2 permissions (shell, dialog, events)
    ├── icons/                # App icons (.ico, .png)
    ├── resources/            # app-package.zip (embedded via include_bytes! for offline)
    └── src/
        ├── main.rs           # Entry point — checks --uninstall flag, else launches GUI
        ├── lib.rs            # Tauri app builder + command handlers
        ├── detect.rs         # Kill running instances + find/uninstall old versions
        ├── extract.rs        # Zip extraction with progress events
        ├── mcp_clients.rs    # Detect 10 MCP clients (Claude, Cursor, Windsurf, etc.)
        ├── shortcuts.rs      # Create Desktop + Start Menu .lnk shortcuts
        ├── registry.rs       # Write/remove uninstall registry entries
        ├── setup_runner.rs   # Run dist/setup/index.js in ELECTRON_RUN_AS_NODE mode
        ├── install.rs        # Main install orchestration (coordinates all steps)
        ├── privilege.rs      # UAC elevation + resumed install request handling
        ├── scope.rs          # Current-user/all-users paths and CLI scope parsing
        ├── uninstall.rs      # Rust uninstaller logic (--uninstall --silent)
        └── download.rs       # Online variant: download zip from GitHub Releases
```

### Build commands

```bash
# Full offline installer build (packages Electron + compresses + builds Tauri)
npm run dist:tauri:offline

# Online installer (no bundled zip — downloads from GitHub Releases at runtime)
npm run dist:tauri:online

# Fast dev build (debug profile, no optimization)
npm run dist:tauri:fast

# Regenerate Electron, shortcut, and Tauri icons from the master SVG
npm run icons:generate

# Just package Electron (no installer build)
npm run package:electron

# Just compress the packaged app to zip
npm run package:compress           # store (fast, no compression)
npm run package:compress:prod      # deflate level 9 (smaller, slower)
```

**Prerequisites for building the Tauri installer:**
- Rust toolchain (`rustup`, `cargo`) — MSVC target (`stable-x86_64-pc-windows-msvc`)
- Visual Studio 2022 Build Tools with the "C++ build tools" workload

The `npm run dist:tauri:*` scripts use `scripts/buildTauri.mjs` as a wrapper
that automatically locates `vcvars64.bat` and `cargo.exe`, then runs the
Tauri build in a single `cmd.exe` process with the MSVC environment set up.
This avoids the need to manually run `vcvars64.bat` before building, and
prevents scoop's BusyBox `link.exe` from shadowing the MSVC linker.

**Windows Defender note:** The default `target/` directory inside the project
may cause file-lock errors (`os error 32`) when Windows Defender scans `.o`
files during compilation. Setting `CARGO_TARGET_DIR` to a temp directory
(e.g. `C:\temp\tauri-build`) avoids this. Alternatively, add a Defender
exclusion for the target directory.

### Install flow

The installer wizard has 5 steps:

1. **Welcome** — intro screen with "Next" button
2. **MCP clients** — checkboxes for 10 detected AI tools (Claude Desktop,
   Claude Code, Cursor, Windsurf, VS Code, VS Code Insiders, Antigravity,
   Codex, Cline, Roo Code). Uninstalled tools are disabled.
3. **Scope and path** — choose current-user installation under
   `%LOCALAPPDATA%\Programs` or all-users installation under `%ProgramFiles%`.
   The all-users option relaunches the installer through UAC and resumes the
   selected settings automatically.
4. **Progress** — extraction bar with live log (Tauri events from Rust backend)
5. **Finish** — success screen with "Launch now" checkbox

The Rust backend (`install.rs`) coordinates these steps:
1. Determine whether UAC is required for the selected scope or cleanup.
2. Kill running instances and remove existing application directories, shortcuts,
   and registry entries directly in Rust (`detect.rs`). No external uninstaller
   executable is invoked.
3. Get the app package zip (embedded `include_bytes!` for offline, downloaded
   for online).
4. Extract zip to the selected install path (`extract.rs`).
5. Run MCP client setup (`setup_runner.rs`) with the selected client IDs.
6. Create per-user or all-users Desktop and Start Menu shortcuts (`shortcuts.rs`).
7. Copy the current Tauri executable as the Rust uninstaller and write the
   matching HKCU or HKLM uninstall registry entry (`registry.rs`).
8. Optionally launch the application.

### Existing installation cleanup

Before extraction, `detect.rs` stops running application processes and discovers
existing current-user and all-users installations through HKCU/HKLM registry
entries and the standard install directories. Rust then removes the installation
directory, matching shortcuts, and uninstall registry entry directly. It never
launches or embeds another uninstall technology. Cleanup under `Program Files`
causes the installer to relaunch through UAC before any files are changed.

User data and MCP client configuration are preserved because cleanup is limited
to the installation directory, application shortcuts, and uninstall registry
metadata.

### Uninstaller

The same Tauri/Rust executable serves as installer and uninstaller. When launched
with `--uninstall`, `uninstall.rs` determines the installation scope, requests
UAC for all-users removal when necessary, stops the application, removes the
scope-appropriate shortcuts and registry entry, and schedules deletion of the
entire install directory after the uninstaller process exits.

### Offline vs online variants

- **Offline** (`--features offline`): The `app-package.zip` is embedded in the
  exe via `include_bytes!`. The exe is ~177 MB but works without internet.
- **Online** (`--features online`): The exe is ~5 MB. It downloads
  `app-package.zip` from GitHub Releases at install time using `reqwest` with
  streaming progress reporting.

### Electron packaging

The Electron app is packaged by `scripts/packageElectron.mjs`:

1. `@electron/packager` creates the Electron binary skeleton (win32-x64)
2. Non-en-US locale `.pak` files are pruned (~45 MB saved)
3. App source (dist, ui/dist, electron, assets, node_modules) is staged in a
   temp directory with `npm ci --omit=dev --ignore-scripts` (production deps only)
4. `@electron/asar` creates `app.asar` with selective unpacking
   (`asarUnpack`: dist, ui/dist, node_modules, electron, assets/icons, package.json)
5. The loose `app/` dir is replaced by `app.asar` + `app.asar.unpacked/`

Output: `release/app-packaged/Android UI MCP Server-win32-x64/` (~426 MB)

Then `scripts/compressApp.mjs` compresses it to `release/app-package.zip`
(~172 MB with deflate, ~426 MB with store) and generates a SHA256 checksum.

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

`test:device` (see `scripts/runTestsOnTarget.mjs`) queries `adb devices` and picks a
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

## Rust workspace (Tauri migration — in progress)

The project is being migrated from Electron+Node.js to 100% Tauri (Rust backend,
React UI retained). The Rust workspace lives at the project root and contains
three crates:

```
Cargo.toml                     # Workspace root (members, shared deps, release profile)
crates/
├── mcp-common/                # Shared crate (installer + server)
│   └── src/
│       ├── lib.rs             # Re-exports
│       ├── scope.rs           # InstallScope (CurrentUser / AllUsers)
│       ├── registry.rs        # Windows uninstall registry entries
│       ├── shortcuts.rs       # Desktop + Start Menu .lnk creation
│       ├── detect.rs          # Find/remove existing installations
│       ├── mcp_clients.rs     # Detect 10 MCP clients (Claude, Cursor, Windsurf, etc.)
│       └── privilege.rs       # UAC elevation (ShellExecuteW "runas")
└── mcp-server/                # Main MCP server crate (82 tools, 3 transports)
    └── src/
        ├── lib.rs             # Module declarations + re-exports
        ├── main.rs            # Binary entry point (tokio + env_logger)
        ├── server.rs          # MCP stdio transport (JSON-RPC 2.0 over stdin/stdout)
        ├── adb/               # ADB client (adb_client crate, pure Rust TCP protocol)
        ├── ui/                # UIAutomator2 bridge (XML parser, selector engine)
        ├── webview/           # Chrome DevTools Protocol client (tokio-tungstenite)
        ├── playwright/        # Playwright controller (CDP-based WebView automation)
        ├── scrcpy/            # Live Preview (H.264 streaming + touch injection)
        ├── emulator/          # AVD management (avdmanager/emulator CLI wrappers)
        ├── setup/             # MCP client config detection + apply
        ├── http/              # HTTP server (axum + socketioxide + REST API)
        └── tools/             # All 82 MCP tool implementations
            ├── registry.rs    # ToolRegistry + McpTool trait
            ├── adb/           # 22 ADB tools
            ├── ui/            # 32 UI tools
            └── pw/            # 28 Playwright/WebView tools
src-tauri/                     # Tauri desktop shell (replaces electron/launcher.cjs)
├── Cargo.toml                 # Tauri deps (tauri, single-instance, shell plugin)
├── tauri.conf.json            # Window config, CSP, bundle settings
├── capabilities/default.json  # Tauri v2 permissions
├── icons/                     # App icons (copied from installer)
└── src/
    ├── main.rs                # Binary entry point (windows_subsystem = "windows")
    └── lib.rs                 # Tauri app builder + background task spawning
```

### Build

```bash
# Set CARGO_TARGET_DIR to a temp dir to avoid Windows Defender file-lock issues
$env:CARGO_TARGET_DIR = "C:/temp/android-mcp-build"

cargo check --workspace         # type-check all crates
cargo build --workspace         # build all crates
cargo build -p mcp-server       # build just the MCP server binary
cargo build -p android-ui-mcp-server-app  # build the Tauri app
```

### Key Rust crate dependencies

| Node.js dep (original) | Rust crate | Notes |
|---|---|---|
| `@modelcontextprotocol/sdk` | `rust-mcp-sdk` 0.10 (server+stdio only) | 100% MCP conformance, stdio transport |
| `@yume-chan/adb` (6 pkgs) | `adb_client` 3.2 | Pure Rust ADB protocol over TCP |
| `socket.io` | `socketioxide` 0.18 | Full Socket.IO v4/v5 server, Axum layer |
| `ws` (CDP) | `tokio-tungstenite` 0.27 | WebSocket client for CDP |
| `sharp` | `image` + `imageproc` | Template matching via `match_template_parallel` |
| `fast-xml-parser` + `xpath` | `quick-xml` | UIAutomator XML hierarchy parsing |
| `execa` | `std::process::Command` / `tokio::process::Command` | |
| `adm-zip` | `zip` (already in installer) | |
| `qrcode` | `qrcode` | |

### Architecture notes

- **MCP stdio transport**: `server.rs` implements a minimal JSON-RPC 2.0 loop over
  stdin/stdout (handles `initialize`, `tools/list`, `tools/call`). Will be replaced
  by `rust-mcp-sdk`'s `StdioTransport` once fully integrated.
- **Tool registry**: `tools/registry.rs` defines the `McpTool` trait (async `execute`)
  and `ToolRegistry` struct. All 82 tools are registered in `register_all()`.
- **Tauri shell**: `src-tauri/src/lib.rs` spawns the MCP server in a dedicated
  `std::thread` (not `tokio::spawn`) because stdio I/O is not `Send`. The HTTP
  server runs in a `tauri::async_runtime::spawn` task.
- **HTTP server**: `http/server.rs` uses axum with socketioxide layer. Serves
  static UI from `../ui/dist` (ServeDir fallback). REST API routes in `http/routes.rs`.
- **CDP tools**: All 28 Playwright tools currently return a placeholder
  "WebView CDP connection not yet established" — they need a runtime device context
  to discover the WebView debugging port via ADB.
