# android-ui-mcp-server

<!-- LANG_NAV_START -->
[العربية](README.ar.md) | [Deutsch](README.de.md) | **[English](README.md)** | [Español](README.es.md) | [Français](README.fr.md) | [हिन्दी](README.hi.md) | [日本語](README.ja.md) | [한국어](README.ko.md) | [Polski](README.pl.md) | [Português](README.pt.md) | [Русский](README.ru.md) | [中文](README.zh.md)
<!-- LANG_NAV_END -->

Android MCP Server for automating Android devices via ADB and UIAutomator2.

It provides **82 MCP tools** in three categories:

| Category | Prefix | Count | Description |
|----------|--------|-------|-------------|
| ADB | `adb_*` | 22 | Device communication via ADB (shell, install, screenshot, logcat, port forwarding, WiFi, etc.) |
| UI | `ui_*` | 32 | UI automation via UIAutomator2 (click, swipe, getTree, OCR, image matching, clipboard, etc.) |
| Playwright | `pw_*` | 28 | WebView automation via Chrome DevTools Protocol (click, eval, React tree, scroll, etc.) |

## Architecture

Each tool is implemented as a class implementing the `McpTool` interface (see `src/tools/McpTool.ts`), following a Java-like convention: **one class = one file**, file name = class name (PascalCase), e.g. `DevicesTool.ts` → `adb_devices`.

```
src/tools/
├── McpTool.ts            # Common interface
├── registry.ts           # Central registration of all tools
├── invocationContext.ts  # AsyncLocalStorage context for logging
├── toolProgress.ts       # Progress reporting
├── adb/                  # 22 ADB tools
├── ui/                   # 32 UI tools
└── pw/                   # 28 Playwright/WebView tools
```

### Admin UI and i18n

The web interface (admin panel) lives in `ui/src/`. It has been rebuilt on a
modular React 19 architecture — every component, hook, and util is a separate
file with JSDoc.

```
ui/src/
├── App.tsx               # Root component — wires hooks and components (~600 lines)
├── types.ts              # Shared types (Snapshot, ActiveSession, SetupPhase, …)
├── i18n/                 # Internationalization (12 languages)
│   ├── index.ts          #   Bundle aggregator, t(), detectLocale()
│   ├── types.ts          #   Locale, LocaleOption types
│   └── ui/               #   UI strings (~160 keys × 12 languages, en = source of truth)
├── hooks/                # React hooks (each state/logic in a separate file)
│   ├── useSocket.ts      #   Socket.io connection + diagnostic-snapshot/log events
│   ├── useBootstrap.ts   #   Initial /bootstrap fetch (TanStack Query)
│   ├── useWizard.ts      #   Wizard state + API handlers (transport, pairing, connect)
│   ├── useSessions.ts    #   Session management (disconnect, reconnect, quick-reconnect)
│   ├── useConsole.ts     #   Console auto-scroll + SimpleBar ref
│   ├── useConnectLookup.ts # Connect-lookup info alert fade animation
│   └── useTools.ts       #   Tool expansion + MD docs fetch
├── components/           # UI components (one file = one component)
│   ├── Header.tsx        #   Header (logo, ADB, language, theme, pin)
│   ├── InfoSection.tsx   #   Status/info banner
│   ├── SessionsList.tsx  #   Active sessions + quick reconnect
│   ├── Wizard.tsx        #   4-step pairing wizard (USB/WiFi/QR/Manual/Connect)
│   ├── AgentsList.tsx    #   AI agents with badges
│   ├── ToolProgress.tsx  #   Call history with progress bars
│   ├── ToolsList.tsx     #   Tool list with MD docs and history
│   └── Diagnostics.tsx   #   Diagnostics panel (console, phase, socket, logs)
└── utils/                # Pure helper functions (no React dependency)
    ├── sessionHelpers.ts #   dedupeSessions, normalizeSnapshot, getSessionDedupKey
    ├── logHelpers.ts     #   parseLogs, translateUiLogMessage, isNativeLogMessage
    ├── formatHelpers.ts  #   formatTemplate, formatJson, escapeRegex
    └── phaseHelpers.ts   #   getPhaseDisplay, getSocketDisplay, logBadgeColor, …
```

The English bundle (`i18n/ui/en.ts`) is the source of truth for UI keys — other
languages inherit missing keys from `en` at runtime. Keys are type-safe
(`UiStrings = typeof en`), so a typo in a key is caught by `tsc` at compile time.

### Electron

The admin panel runs in a dedicated **Electron** app (v43) instead of the
system's default browser. The MCP server is the main process — after startup
and selecting an HTTP port, it spawns the Electron process as a detached
child (`stdio: 'ignore'`), which reads the port from a temp file and loads
`http://127.0.0.1:{port}/`. This keeps the server's stdio connected to the AI
agent (MCP protocol), while Electron runs independently as the UI window.

When Electron is not available (e.g. CI, headless environments), the server
automatically opens the default browser as a fallback.

```
electron/
└── launcher.cjs        # Electron main process — sole entry point, spawns server + opens dashboard
```

## Build

```
npm run build         # vite build (UI) + tsc (server) + knip + trivy-scan (blocking gates)
npm run build:ui      # only build the admin UI bundle
npm run build:full    # build (same as build, kept for backward compatibility)
npm run knip          # standalone dead-code scan (knip)
npm run dev           # run the server in dev mode (tsx, auto-spawn Electron)
npm start             # run the compiled server (node dist/index.js, auto-spawn Electron)
npm run electron      # run Electron standalone (connects to an already-running server)
```

## Tests

```
npm test             # full suite (vitest run); e2e skipped without MCP_TEST_SERIAL
npm run test:watch   # watch mode
npm run test:coverage
npm run test:emulator  # boot an AVD emulator and run the full tests (e2e + test agent)
npm run test:device    # select a real device and run the full tests
```

See [AGENTS.md](AGENTS.md) for details.

## Security (Trivy CVE scan)

The project uses [`@b2bc-devkit/trivy-scan`](https://github.com/b2bc-devkit/trivy-scan) to run
[Aqua Security's Trivy](https://aquasecurity.github.io/trivy/) vulnerability scanner.
`trivy-scan` downloads the official Trivy binary for your OS/CPU on first use, verifies its SHA-256
checksum, and caches it in your user cache directory. No manual installation is required.

```
npm run trivy:scan  # HIGH/CRITICAL scan (table output); configured via trivy.yaml
```

In CI (`.github/workflows/ci.yml`), the `test` job runs the full Wireit build including `trivy:scan` as a
blocking gate, and a separate `security-reports` job generates JSON + HTML reports as artifacts.

## Dead code analysis (Knip)

The project uses [Knip](https://knip.dev/) to detect unused files, exports, dependencies, and types.
Knip is a **blocking step** in `npm run build` (after `tsc`), so any dead code will fail the build
both locally and in CI.

```
npm run knip              # standalone scan (exit code 1 if issues found)
npx knip --no-exit-code   # report without exit code
```

Configuration lives in `knip.json`. Entry points: `scripts/*.mjs`, `ui/src/App.tsx`, `tests/**/*.test.ts`
(knip auto-detects `src/index.ts` and `ui/src/main.tsx` from `package.json`/`tsconfig.json`).

## Libraries & tooling

The project is built on a modern, CPU-conscious toolchain. Key libraries and tools:

| Tool | Version | Role |
|------|---------|------|
| [TypeScript](https://www.typescriptlang.org/) | 7.x | Type-safe server + UI (strict mode) |
| [Vite](https://vitejs.dev/) | 8.x | Admin UI bundler (React 19 + Ant Design 6) |
| [Vitest](https://vitest.dev/) | 4.x | Test runner (unit + contract + e2e) |
| [Biome](https://biomejs.dev/) | 2.x | Lint + format (replaces ESLint/Prettier, `all` rules + nursery) |
| [Knip](https://knip.dev/) | 6.x | Dead-code analysis (blocking build gate) |
| [Wireit](https://github.com/google/wireit) | 0.14.x | Caching build orchestrator (wires `npm run build` steps) |
| [Trivy](https://aquasecurity.github.io/trivy/) | — | HIGH/CRITICAL CVE scan (`@b2bc-devkit/trivy-scan` wrapper) |
| [Electron](https://www.electronjs.org/) | 43.x | Desktop shell for the admin dashboard |

All build steps (`tsc`, `vite`, `knip`, `biome:check`, `trivy:scan`) are wired
through Wireit and run as a single `npm run build` with caching and parallel execution.

## Startup WiFi setup

- By default, the interactive WiFi startup wizard **always runs** at MCP startup and opens the Web UI in a browser.
- You can disable it explicitly with `ADB_WIFI_STARTUP_PROMPT=0` (or `false` / `no` / `off`).
- When the wizard is disabled (`ADB_WIFI_STARTUP_PROMPT=0`), the server can use environment variables (`ADB_WIFI_PAIRING_*`, `ADB_WIFI_CONNECT_*`) without opening the UI.

See [WIFI_CONFIGURATION.md](WIFI_CONFIGURATION.md) for details.

## Device selection (`serial`)

Tools that execute commands on a device support an optional `serial` field.

### Behavior

- if you provide `serial` → the command targets the specified device,
- if you omit `serial` and there is exactly 1 `device` → the server selects it automatically,
- if you omit `serial` and there is more than 1 `device` → the server returns a clear error with a list of serials and an example.

Example error:

`Multiple connected Android devices detected (...). Provide 'serial' in tool input. Example: { "serial": "192.168.1.190:37395" }`

## `adb_run_as_shell`

Runs a command in the application's UID context via `run-as`.

### Parameters

- `packageName` (required) — e.g. `com.mparted`
- `command` (required) — shell command executed under `run-as`
- `serial` (optional) — target device

### Usage example

```json
{
	"packageName": "com.mparted",
	"serial": "192.168.1.190:37395",
	"command": "/data/user/0/com.mparted/files/tools/arm64-v8a/bin/blkid --help >/data/local/tmp/mp_runas_blkid.out 2>&1; echo EXIT:$?; tail -n 40 /data/local/tmp/mp_runas_blkid.out"
}
```

### `run-as` requirements

- the app must be installed,
- the app must support `run-as` (debuggable),
- the command is executed via `sh -c` (supports redirections, `;`, `|`, etc.).

## WebView and Playwright/React tools (`pw_*`)

The Playwright/React tools for WebView operate on an active CDP connection.

### Connection handling

- if there is no active connection and exactly **1** WebView is detected → the connection is established automatically,
- if **more than 1** WebView is detected → you must specify `packageName` (works in all `pw_*` tools, e.g. `pw_getReactTree`, `pw_click`) or manually use `ui_webview` with the `connect` command,
- if no WebView is detected → make sure the WebView screen is visible and `webContentsDebuggingEnabled=true`.

### Parallel `pw_*` invocations

- `pw_*` requests are serialized per controller session to avoid RPC races on parallel calls (e.g. `pw_eval` + `pw_getReactTree`).
- The queue slot wait time can be changed via `MCP_PLAYWRIGHT_QUEUE_TIMEOUT_MS` (default `20000`).

### Smoke scenario (WebView + `pw_*`)

The following sequence lets you quickly verify that the CDP channel and `pw_*` tools work correctly.

1) List available WebViews

```json
{
	"command": "list"
}
```

2) (Optional) explicit connect when multiple WebViews are present

```json
{
	"command": "connect",
	"packageName": "com.example.app"
}
```

3) Simple JS test in the WebView

```json
{
	"expression": "document.title",
	"packageName": "com.example.app"
}
```

4) React tree test

```json
{
	"maxDepth": 4,
	"packageName": "com.example.app"
}
```

Note: `pw_getReactTree` now has a fast preflight. When the current WebView has no React hook (`__REACT_DEVTOOLS_GLOBAL_HOOK__`), the tool immediately returns an empty structure and a `warning` instead of waiting for the full RPC timeout.

Expected result:
- no `Not connected to any WebView` error,
- a correct response for `pw_eval`,
- a returned tree (or a controlled message if the screen is not a React app).

On a failed `connect`, the response now includes:
- `error` with the specific reason (`Reason: ...`),
- `details` (including `packageName`, `socketName`, a diagnostic hint).

## Tool documentation

Detailed documentation for each tool (parameters, examples) lives in the `docs/tools/` directory:

- `docs/tools/ar/` — documentation in Arabic
- `docs/tools/de/` — documentation in German

## CI

`.github/workflows/ci.yml` runs on push/PR to `main`, on both `ubuntu-latest` and `windows-latest`:
- `npm ci && npm run build && npm run test:coverage`
- A separate `security-scan` job runs the Trivy CVE scan (HIGH/CRITICAL, `--ignore-unfixed`)
