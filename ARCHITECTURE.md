# Architecture

This document describes the high-level architecture of the Android UI MCP Server.

> For developer setup and contribution guidelines, see [CONTRIBUTING.md](CONTRIBUTING.md).
> For the HTTP API reference, see [API.md](API.md).
> For AI agents working in this repo, see [AGENTS.md](AGENTS.md).

## Overview

The Android UI MCP Server is a tool that lets AI agents (Claude, Cursor,
Windsurf, etc.) control Android devices and emulators. It provides 82 MCP tools
for ADB commands, UI automation, and WebView/Playwright automation.

```
┌─────────────────────────────────────────────────────────────────┐
│  AI Client (Claude Code, Cursor, Windsurf, etc.)                │
│  ┌───────────────────────────────────────────────────────────┐  │
│  │  MCP stdio transport                                       │  │
│  │  Spawns: android-mcp-server (Rust binary)                  │  │
│  └───────────────────────────────────────────────────────────┘  │
└──────────────────────────┬──────────────────────────────────────┘
                           │ stdio (JSON-RPC)
                           ▼
┌─────────────────────────────────────────────────────────────────┐
│  MCP Server (Rust binary: android-mcp-server)                    │
│  ┌─────────────┐  ┌─────────────┐  ┌─────────────────────────┐  │
│  │  stdio      │  │  HTTP       │  │  82 MCP Tools           │  │
│  │  transport  │  │  server     │  │  (ADB, UI, Playwright)  │  │
│  │  (JSON-RPC) │  │  (axum)     │  │                         │  │
│  └─────────────┘  └──────┬──────┘  └─────────────────────────┘  │
│                          │                                       │
│  ┌───────────────────────┴───────────────────────────────────┐  │
│  │  Admin Dashboard (React UI served by axum ServeDir)        │  │
│  │  - WiFi wizard    - Session management                     │  │
│  │  - Device preview  - Setup MCP clients                     │  │
│  │  - Emulator mgr    - Tool documentation                    │  │
│  └───────────────────────────────────────────────────────────┘  │
└──────────────────────────┬──────────────────────────────────────┘
                           │ ADB / scrcpy / CDP
                           ▼
┌─────────────────────────────────────────────────────────────────┐
│  Android Device / Emulator                                       │
│  - ADB shell commands                                            │
│  - UI automation (uiautomator, input)                            │
│  - Scrcpy live preview (H.264 stream)                           │
│  - WebView DevTools Protocol (CDP)                               │
└─────────────────────────────────────────────────────────────────┘
```

## Components

### 1. MCP Server (`crates/mcp-server/`)

The core Rust binary that provides the MCP stdio transport and HTTP admin UI.

**Entry point:** `src/main.rs` → `server::run_server()`

- **stdio transport** — JSON-RPC over stdin/stdout for AI clients
- **HTTP server** — axum + socketioxide for the admin dashboard
  - 33 REST endpoints (see [API.md](API.md))
  - Socket.IO real-time events
  - Static file serving (React UI from `ui/dist/`)
  - CORS restricted to localhost
  - Gzip + brotli compression
- **82 MCP tools** — struct-based, one file per tool:
  - `tools/adb/` — 22 ADB tools
  - `tools/ui/` — 32 UI automation tools
  - `tools/pw/` — 28 Playwright/WebView tools

### 2. Shared Crate (`crates/mcp-common/`)

Shared types and utilities used by both the MCP server and the installer:
- MCP client detection (10 clients)
- Tool definition types
- Install scope management
- Shortcut creation

### 3. Tauri Desktop App (`src-tauri/`)

The desktop shell for the admin dashboard. Replaces the former Electron app.

- Uses `tauri-plugin-single-instance` for single-window enforcement
- Starts the HTTP server in a background task
- Shows a loading page, then navigates the WebView to `http://127.0.0.1:{port}/`
- 120-second timeout for HTTP server startup (Windows Defender scan delay)

### 4. React Frontend (`ui/src/`)

The admin dashboard UI, served by the Rust HTTP server:
- React 18 + Ant Design
- 12-language i18n support
- Socket.IO client for real-time diagnostics
- Hooks-based architecture (one file per concern)

### 5. Windows Installer (`installer/`)

Custom Tauri-based installer/uninstaller:
- 5-step wizard (welcome → MCP clients → scope/path → progress → finish)
- Offline variant: embeds `app-package.zip` via `include_bytes!`
- Online variant: downloads zip from GitHub Releases at runtime
- Handles UAC elevation for all-users installation
- Creates Desktop + Start Menu shortcuts
- Writes uninstall registry entries (HKCU or HKLM)

## Data Flow

### MCP Tool Invocation (stdio)

```
AI Client → stdin (JSON-RPC) → MCP Server → ToolRegistry → Tool struct → ADB/UI/PW → result → stdout (JSON-RPC) → AI Client
```

### Admin Dashboard (HTTP)

```
Browser/Tauri → HTTP GET /bootstrap → React app loads
             → Socket.IO connect → diagnostic-snapshot (every 2s) + diagnostic-log
             → HTTP POST /wizard/* → AdbManager → adb pair/connect
             → HTTP POST /control/* → AdbManager → adb commands
```

### Live Preview (WebSocket)

```
Browser → WS /live-preview?serial=xxx → ScrcpySessionManager
       → ADB reverse tunnel → scrcpy-server.jar on device
       → H.264 video stream → WebSocket frames → Browser canvas
       ← Touch/control events ← Browser ← WebSocket ← ScrcpySessionManager
```

## Build System

- **Wireit** — incremental caching with content hashing for npm scripts
- **Cargo** — Rust build system for `crates/mcp-server/`, `crates/mcp-common/`, `src-tauri/`, `installer/src-tauri/`
- **Vite** — React frontend bundler
- **Biome** — linter + formatter (replaces ESLint + Prettier)
- **Trivy** — security vulnerability scanner

### Build chain

```
npm run build
  → build:ui (Vite → ui/dist/)
  → biome:check (lint + format)
  → trivy:scan (security)

npm run dist:tauri:offline
  → build:rust (cargo build --release -p mcp-server)
  → packageApp.mjs (zip binary + ui/dist → app-package.zip)
  → buildTauri.mjs (tauri build with VS 2026 env)
  → finalizeTauri.mjs (copy installer to release/)
```

## Process Model

- **`android-mcp-server`** — the main Rust binary. AI clients spawn this
  directly for stdio transport. It starts an HTTP server on a random port
  (or `ANDROID_MCP_HTTP_PORT`) and writes the port to a temp file.
- **Tauri app** — the desktop dashboard. Starts the HTTP server in a
  background task and opens a WebView. Uses single-instance lock so only
  one dashboard window exists regardless of how many MCP server instances
  are running.
- **Installer** — standalone `.exe` that extracts the app package, writes
  MCP client configs, creates shortcuts, and registers uninstall info.

## Security Model

- HTTP server binds to `127.0.0.1` only — no external network access
- CORS restricted to localhost/127.0.0.1/tauri origins
- No authentication (localhost-only by design)
- No rate limiting (localhost-only by design)
- CSP: `unsafe-eval` removed, `unsafe-inline` retained for loading page
- ADB shell tool: command injection is by design (AI agent tool)
- See [TODO.md](TODO.md) for future hardening options
