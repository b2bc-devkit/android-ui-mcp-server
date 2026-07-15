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

**100% Rust backend.** Each tool is a struct implementing the `McpTool` trait (see `crates/mcp-server/src/tools/mcp_tool.rs`), following the convention: **one struct = one file**, file name = tool name (snake_case), e.g. `click.rs` → `ui_click`.

```
crates/mcp-server/src/tools/
├── mcp_tool.rs           # Common trait
├── registry.rs           # Central registration of all tools
├── adb/                  # 22 ADB tools
├── ui/                   # 32 UI tools
└── pw/                   # 28 Playwright/WebView tools
```

The server binary (`android-mcp-server`) starts both the MCP stdio transport (for AI agents) and an HTTP admin UI server (axum + Socket.io) concurrently.

### Admin UI and i18n

The web interface (admin panel) lives in `ui/src/`. It is a React 19 frontend served by the Rust HTTP server.

```
ui/src/
├── App.tsx               # Root component — wires hooks and components
├── types.ts              # Shared types (Snapshot, ActiveSession, SetupPhase, …)
├── i18n/                 # Internationalization (12 languages)
│   ├── index.ts          #   Bundle aggregator, t(), detectLocale()
│   ├── types.ts          #   Locale, LocaleOption types
│   └── ui/               #   UI strings (~160 keys × 12 languages, en = source of truth)
├── hooks/                # React hooks (each state/logic in a separate file)
├── components/           # UI components (one file = one component)
└── utils/                # Pure helper functions (no React dependency)
```

### Tauri Desktop App

The admin panel runs in a **Tauri** desktop app (replaces the former Electron app). The Tauri app starts the HTTP server in a background task and opens a WebView window. AI clients spawn the `android-mcp-server` binary directly for stdio transport.

## Build

```
npm run build         # vite build (UI) + biome:check (lint) + trivy-scan (blocking gates)
npm run build:ui      # only build the admin UI bundle
npm run build:rust    # cargo build --release -p mcp-server (Rust backend)
npm run build:tauri   # cargo build --release -p android-ui-mcp-installer (Tauri app)
npm run dev           # run the server in dev mode (cargo run -p mcp-server)
npm start             # same as dev (cargo run -p mcp-server)
```

## Tests

```
cargo test -p mcp-server    # Rust unit tests
cargo test -p mcp-common    # shared crate tests
cargo clippy -p mcp-server  # lint (pedantic/nursery gates)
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
blocking gate, plus `cargo check` and `cargo clippy`. A separate `security-reports` job generates JSON + HTML reports as artifacts.

## Libraries & tooling

The project is built on a modern, CPU-conscious toolchain. Key libraries and tools:

| Tool | Version | Role |
|------|---------|------|
| [Rust](https://www.rust-lang.org/) | stable | Backend server (82 MCP tools, HTTP, stdio, scrcpy, OCR) |
| [TypeScript](https://www.typescriptlang.org/) | 7.x | Frontend UI only (React 19 + Ant Design 6) |
| [Vite](https://vitejs.dev/) | 8.x | Admin UI bundler |
| [Biome](https://biomejs.dev/) | 2.x | Lint + format (replaces ESLint/Prettier, `all` rules + nursery) |
| [Wireit](https://github.com/google/wireit) | 0.14.x | Caching build orchestrator (wires `npm run build` steps) |
| [Trivy](https://aquasecurity.github.io/trivy/) | — | HIGH/CRITICAL CVE scan (`@b2bc-devkit/trivy-scan` wrapper) |
| [Tauri](https://tauri.app/) | 2.x | Desktop shell for the admin dashboard (replaces Electron) |

Build steps (`vite`, `biome:check`, `trivy:scan`) are wired through Wireit and run as a single `npm run build` with caching. Rust is verified via `cargo check` and `cargo clippy`.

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
