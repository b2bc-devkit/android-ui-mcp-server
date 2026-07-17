# Architecture

This document describes the high-level architecture of the Android UI MCP Server.

> For developer setup and contribution guidelines, see [CONTRIBUTING.md](CONTRIBUTING.md).
> For the HTTP API reference, see [API.md](API.md).
> For AI agents working in this repo, see [AGENTS.md](AGENTS.md).
> For the daemon + shim implementation plan and audit log, see [TODO.md](TODO.md).

## Overview

The Android UI MCP Server is a tool that lets AI agents (Claude, Cursor,
Windsurf, etc.) control Android devices and emulators. It provides 82 MCP tools
for ADB commands, UI automation, and WebView/Playwright automation.

Since v3.0 the server uses a **daemon + thin stdio shim** architecture. A single
daemon instance owns all shared state (ADB pool, emulator cache, diagnostics,
tool registry). AI clients still spawn `android-mcp-server`, but the binary
auto-detects whether a daemon is already running:

- **No daemon running** → the process becomes the daemon (HTTP server + TCP MCP
  listener + stdio JSON-RPC loop for the first client).
- **Daemon already running** → the process enters *shim mode* and bridges
  stdio ↔ TCP to the daemon. Zero MCP logic, minimal overhead.

This eliminates the previous "N instances" problem where each AI client spawned
its own server with redundant HTTP servers, ADB polling, and emulator caches.

```mermaid
graph TB
    subgraph "AI Clients (each spawns android-mcp-server)"
        AC1["Claude Code"]
        AC2["Cursor"]
        AC3["Windsurf"]
    end

    AC1 -->|"stdio (JSON-RPC)"| DAEMON
    AC2 -->|"stdio → shim → TCP"| DAEMON
    AC3 -->|"stdio → shim → TCP"| DAEMON

    subgraph "DAEMON (single process)"
        DAEMON["android-mcp-server<br/>(daemon mode)"]
        STDIO["stdio loop<br/>(first client)"]
        TCP["TCP MCP listener<br/>(shim connections)"]
        HTTP["HTTP server (axum)<br/>+ Socket.IO"]
        REG["ToolRegistry<br/>(82 tools + per-serial mutex)"]
        DIAG["Diagnostics<br/>(emit_snapshot + change detection)"]
        ADB["ADB pool"]
        EMU["Emulator cache"]

        DAEMON --- STDIO
        DAEMON --- TCP
        DAEMON --- HTTP
        DAEMON --- REG
        DAEMON --- DIAG
        DAEMON --- ADB
        DAEMON --- EMU
    end

    TAURI["Tauri app<br/>(dashboard viewer)"]
    TAURI -->|"HTTP / Socket.IO"| HTTP

    DAEMON -->|"ADB / scrcpy / CDP"| DEVICE["Android Device / Emulator"]

    subgraph "SHIM processes (thin, per AI client)"
        SHIM1["shim #1<br/>(Cursor)"]
        SHIM2["shim #2<br/>(Windsurf)"]
    end

    SHIM1 -->|"TCP"| TCP
    SHIM2 -->|"TCP"| TCP
```

## Daemon + Shim Architecture

### Role detection (`main.rs`)

When `android-mcp-server` starts, it checks whether a daemon is already running
via a **port file** + **TCP probe**:

```mermaid
flowchart TD
    START["main() starts"] --> FORCE{"ANDROID_MCP_<br/>FORCE_STANDALONE=1?"}
    FORCE -->|"yes"| DAEMON["Start daemon mode<br/>run_server()"]
    FORCE -->|"no"| READ["Read mcp-port file"]
    READ --> EXISTS{"Port file<br/>exists?"}
    EXISTS -->|"no"| DAEMON
    EXISTS -->|"yes"| PROBE["TCP probe<br/>can_connect(port)"]
    PROBE --> ALIVE{"Daemon<br/>alive?"}
    ALIVE -->|"yes"| SHIM["Start shim mode<br/>run_shim(port)"]
    ALIVE -->|"no"| STALE["Remove stale port file<br/>→ Start daemon mode"]
    STALE --> DAEMON
```

### Daemon mode (`server.rs` + `daemon.rs`)

The daemon runs three concurrent tasks:

1. **HTTP admin UI server** (background) — axum + Socket.IO, serves the React
   dashboard, REST API, and WebSocket live preview.
2. **TCP MCP listener** (background) — accepts connections from shim processes
   spawned by other AI clients. Each TCP connection is a full JSON-RPC 2.0
   session.
3. **stdio JSON-RPC loop** (main task) — for the first AI client (zero TCP
   overhead).

```mermaid
flowchart LR
    subgraph "Daemon process"
        MAIN["main task<br/>stdio loop<br/>(first AI client)"]
        HTTP_TASK["background task<br/>HTTP server (axum)"]
        TCP_TASK["background task<br/>TCP MCP listener"]
        WATCHDOG["background task<br/>idle watchdog"]
        REG["ToolRegistry (shared)"]
        DIAG["Diagnostics (shared)"]
        LIFE["DaemonLifecycle<br/>(AtomicU32 connections)"]
    end

    MAIN -->|"uses"| REG
    MAIN -->|"uses"| DIAG
    MAIN -->|"registers"| LIFE
    TCP_TASK -->|"uses"| REG
    TCP_TASK -->|"uses"| DIAG
    TCP_TASK -->|"tracks"| LIFE
    HTTP_TASK -->|"uses"| REG
    HTTP_TASK -->|"uses"| DIAG
    WATCHDOG -->|"monitors"| LIFE
    WATCHDOG -->|"requests shutdown"| LIFE
```

### Shim mode (`shim.rs`)

The shim is a **thin stdio ↔ TCP bridge** — zero MCP logic, ~0 MB beyond the
tokio runtime. It connects to the daemon's TCP MCP listener and pipes bytes in
both directions:

```mermaid
flowchart LR
    subgraph "Shim process"
        STDIN["stdin<br/>(from AI client)"]
        STDOUT["stdout<br/>(to AI client)"]
        COPY1["tokio::io::copy<br/>stdin → TCP"]
        COPY2["tokio::io::copy<br/>TCP → stdout"]
    end

    STDIN --> COPY1 -->|"TCP write"| DAEMON["daemon TCP socket"]
    DAEMON -->|"TCP read"| COPY2 --> STDOUT

    COPY1 -.->|"select! — either<br/>direction closes"| EXIT["shim exits"]
    COPY2 -.-> EXIT
```

The shim uses `tokio::select!` (not `try_join!`) so it exits as soon as either
direction closes:
- **Daemon dies** → TCP read returns EOF → shim exits immediately (AI client
  respawns, new daemon starts, recovery ~1s).
- **AI client closes stdin** → shim shuts down TCP write half, drains remaining
  daemon responses to stdout, then exits.

### Daemon lifecycle (`daemon.rs`)

The daemon stays alive as long as at least one client (stdio, TCP, or Tauri) is
connected. When the last client disconnects, a configurable grace period starts
(default 30s). If no new client connects within the grace period, the daemon
shuts down gracefully.

```mermaid
stateDiagram-v2
    [*] --> Starting
    Starting --> Running: HTTP + TCP + stdio started
    Running --> Idle: last client disconnects
    Idle --> Running: new client connects (within grace period)
    Idle --> Shutdown: grace period elapsed (30s)
    Running --> Shutdown: all clients gone + grace period
    Shutdown --> [*]: remove port files, exit

    note right of Running
        Active connections tracked via
        AtomicU32 (stdio + TCP + Tauri)
    end note

    note right of Idle
        ANDROID_MCP_DAEMON_IDLE_TIMEOUT_SECS=30
        0 = never shutdown (CI servers)
    end note
```

### Per-serial mutex (`tools/registry.rs`)

When two AI agents call `ui_click` on the same device concurrently, the daemon
serializes them via a per-serial `tokio::sync::Mutex`. Read-only tools
(screenshot, getTree, devices) bypass the lock.

```mermaid
sequenceDiagram
    participant Agent1 as Claude (stdio)
    participant Agent2 as Cursor (TCP shim)
    participant Reg as ToolRegistry
    participant Lock as Mutex<()><br/>[serial=emulator-5554]
    participant Tool as ui_click tool

    Agent1->>Reg: tools/call ui_click {serial: "emulator-5554"}
    Reg->>Lock: lock().await
    Reg->>Tool: execute(args)
    Tool-->>Reg: result
    Reg-->>Agent1: response

    Note over Agent2,Lock: Agent2's call waits for Agent1's lock

    Agent2->>Reg: tools/call ui_click {serial: "emulator-5554"}
    Reg->>Lock: lock().await (blocked)
    Reg->>Lock: lock().await (acquired)
    Reg->>Tool: execute(args)
    Tool-->>Reg: result
    Reg-->>Agent2: response
```

**47 state-mutating tools** are serialized per-device:
- UI: `ui_click`, `ui_swipe`, `ui_input_text`, `ui_press_key`, `ui_back`,
  `ui_home`, `ui_launch_app`, `ui_play_actions`, `ui_set_clipboard`, etc.
- ADB: `adb_install`, `adb_uninstall`, `adb_shell`, `adb_push`,
  `adb_start_activity`, `adb_forward_port`, etc.
- Playwright: `pw_click`, `pw_fill`, `pw_press`, `pw_scroll`, `pw_eval`,
  `pw_inject_script`, `pw_react_click`, etc.

## Components

### 1. MCP Server (`crates/mcp-server/`)

The core Rust binary that provides the MCP stdio transport, TCP MCP listener,
and HTTP admin UI.

**Entry point:** `src/main.rs` → auto-detects daemon vs shim → `run_server()` or
`run_shim()`

- **stdio transport** — JSON-RPC over stdin/stdout for the first AI client
- **TCP MCP listener** — JSON-RPC over TCP for shim connections (other AI clients)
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
- **ToolRegistry** — shared between HTTP server, TCP listener, and stdio loop.
  Per-serial mutex for state-mutating tools (47 tools serialized per-device).
- **Diagnostics** — shared state with `emit_snapshot()` change detection
  (excludes volatile `elapsed_ms` and `logs` fields). `set_*` methods emit
  immediately; background broadcaster polls every 2s as a fallback.

### 2. Shared Crate (`crates/mcp-common/`)

Shared types and utilities used by both the MCP server and the installer:
- MCP client detection (10 clients)
- Tool definition types
- Install scope management
- Shortcut creation

### 3. Tauri Desktop App (`src-tauri/`)

The desktop shell for the admin dashboard. Replaces the former Electron app.

- Uses `tauri-plugin-single-instance` for single-window enforcement
- On startup, checks if a daemon is already running (via `dashboard-port` file):
  - **Daemon alive** → navigates WebView to `http://127.0.0.1:{port}/` (pure
    viewer mode, no duplicate HTTP server)
  - **No daemon** → starts daemon via `run_daemon_no_stdio()` (HTTP + TCP
    listener, no stdio loop), waits for port, navigates WebView
- Registers as a persistent connection in `DaemonLifecycle` so the idle watchdog
  doesn't shut down the daemon while the Tauri window is open
- 120-second timeout for HTTP server startup (Windows Defender scan delay)
- On window close: sends shutdown signal to HTTP server, process exits

### 4. React Frontend (`ui/src/`)

The admin dashboard UI, served by the Rust HTTP server:
- React 18 + Ant Design
- 12-language i18n support
- Socket.IO client for real-time diagnostics
- Hooks-based architecture (one file per concern)
- Shows all connected AI agents in real-time (via `ai_agents` in snapshot)

### 5. Windows Installer (`installer/`)

Custom Tauri-based installer/uninstaller:
- 5-step wizard (welcome → MCP clients → scope/path → progress → finish)
- Offline variant: embeds `app-package.zip` via `include_bytes!`
- Online variant: downloads zip from GitHub Releases at runtime
- Handles UAC elevation for all-users installation
- Creates Desktop + Start Menu shortcuts
- Writes uninstall registry entries (HKCU or HKLM)

## Data Flow

### MCP Tool Invocation (stdio — first client)

```mermaid
sequenceDiagram
    participant Client as AI Client (stdio)
    participant Daemon as Daemon (stdio loop)
    participant Reg as ToolRegistry
    participant Tool as Tool struct
    participant ADB as ADB / Device

    Client->>Daemon: initialize {clientInfo: {name: "claude-code"}}
    Daemon->>Daemon: register_agent() → AiAgent in Diagnostics
    Daemon-->>Client: initialize response

    Client->>Daemon: tools/call {name: "ui_click", args: {serial, x, y}}
    Daemon->>Daemon: update_agent_activity(Some("ui_click"))
    Daemon->>Reg: execute_tool("ui_click", args)
    Reg->>Reg: acquire per-serial mutex
    Reg->>Tool: execute(args)
    Tool->>ADB: adb shell input tap x y
    ADB-->>Tool: ok
    Tool-->>Reg: ToolResult
    Reg-->>Daemon: result
    Daemon->>Daemon: update_agent_activity(None)
    Daemon-->>Client: tools/call response
```

### MCP Tool Invocation (TCP — shim client)

```mermaid
sequenceDiagram
    participant Client as AI Client (stdio)
    participant Shim as Shim process
    participant Daemon as Daemon (TCP session)
    participant Reg as ToolRegistry
    participant Tool as Tool struct

    Client->>Shim: stdin: tools/call {name: "ui_click", ...}
    Shim->>Daemon: TCP: tools/call {name: "ui_click", ...}
    Daemon->>Daemon: register_agent() → AiAgent
    Daemon->>Reg: execute_tool("ui_click", args)
    Reg->>Tool: execute(args)
    Tool-->>Reg: ToolResult
    Reg-->>Daemon: result
    Daemon->>Shim: TCP: response
    Shim->>Client: stdout: response
```

### Admin Dashboard (HTTP + Socket.IO)

```mermaid
sequenceDiagram
    participant Browser as Browser / Tauri WebView
    participant HTTP as HTTP Server (axum)
    participant Diag as Diagnostics
    participant ADB as ADB Manager

    Browser->>HTTP: GET /bootstrap
    HTTP-->>Browser: React app (HTML + JS)

    Browser->>HTTP: Socket.IO connect
    HTTP-->>Browser: diagnostic-snapshot (initial)
    HTTP-->>Browser: emulators-update (cached)

    loop Every 2s (background broadcaster)
        HTTP->>Diag: emit_snapshot() (change detection)
        Diag-->>Browser: diagnostic-snapshot (if changed)
    end

    Browser->>HTTP: POST /wizard/connect
    HTTP->>ADB: adb pair / connect
    ADB-->>HTTP: success
    HTTP->>Diag: set_phase("connected") → emit_snapshot()
    Diag-->>Browser: diagnostic-snapshot (immediate push)
```

### Live Preview (WebSocket)

```
Browser → WS /live-preview?serial=xxx → ScrcpySessionManager
       → ADB reverse tunnel → scrcpy-server.jar on device
       → H.264 video stream → WebSocket frames → Browser canvas
       ← Touch/control events ← Browser ← WebSocket ← ScrcpySessionManager
```

## Port Discovery

The daemon uses two port files in the system temp directory:

```mermaid
graph LR
    subgraph "Temp directory"
        DASH["android-ui-mcp-server.<br/>dashboard-port"]
        MCP["android-ui-mcp-server.<br/>mcp-port"]
    end

    DAEMON["Daemon process"] -->|"writes HTTP port"| DASH
    DAEMON -->|"writes TCP MCP port"| MCP

    TAURI["Tauri app"] -->|"reads"| DASH
    SHIM["Shim process"] -->|"reads"| MCP
    NEW["New android-mcp-server<br/>process (main.rs)"] -->|"reads"| MCP
```

| File | Contents | Written by | Read by |
|------|----------|------------|---------|
| `dashboard-port` | HTTP port number | HTTP server on bind | Tauri app (viewer mode detection) |
| `mcp-port` | TCP MCP port number | TCP listener on bind | `main.rs` (daemon detection), shim processes |

Both files are removed on graceful shutdown. Stale files (daemon crashed) are
detected via TCP probe and removed by the next `main.rs` invocation.

## Environment Variables

| Variable | Default | Description |
|----------|---------|-------------|
| `ANDROID_MCP_FORCE_STANDALONE` | unset | If set, always run as daemon (never shim). For debugging. |
| `ANDROID_MCP_DISABLE_HTTP` | unset | If set, skip the HTTP admin UI (headless daemon). |
| `ANDROID_MCP_HTTP_PORT` | random | Fixed HTTP port (otherwise ephemeral). |
| `ANDROID_MCP_DAEMON_IDLE_TIMEOUT_SECS` | `30` | Grace period after last client disconnects. `0` = never shutdown. |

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

- **`android-mcp-server` (daemon)** — the main Rust binary. The first AI client
  to spawn it becomes the daemon. Owns the HTTP server, TCP MCP listener, ADB
  pool, emulator cache, diagnostics, and tool registry. Stays alive until all
  clients disconnect + grace period elapses.
- **`android-mcp-server` (shim)** — subsequent AI clients spawn this. Connects
  to the daemon's TCP MCP listener and bridges stdio ↔ TCP. Zero MCP logic,
  minimal overhead. Exits when the daemon dies (AI client respawns → new daemon).
- **Tauri app** — the desktop dashboard. Connects to an existing daemon's HTTP
  server (viewer mode) or starts a new daemon via `run_daemon_no_stdio()`. Uses
  single-instance lock so only one dashboard window exists. Keeps the daemon
  alive while the window is open.
- **Installer** — standalone `.exe` that extracts the app package, writes MCP
  client configs, creates shortcuts, and registers uninstall info.

## Security Model

- HTTP server binds to `127.0.0.1` only — no external network access
- TCP MCP listener binds to `127.0.0.1` only — no external network access
- CORS restricted to localhost/127.0.0.1/tauri origins
- No authentication (localhost-only by design)
- No rate limiting (localhost-only by design)
- CSP: `unsafe-eval` removed, `unsafe-inline` retained for loading page
- ADB shell tool: command injection is by design (AI agent tool)
- See [TODO.md](TODO.md) for future hardening options
