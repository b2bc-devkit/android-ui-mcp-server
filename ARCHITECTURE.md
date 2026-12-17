# Architecture

This document describes the high-level architecture of the Android UI MCP Server.

> For AI agents working in this repo, see [AGENTS.md](AGENTS.md).
> For the native IPC command reference, see [API.md](API.md).
> For developer setup and contribution guidelines, see [CONTRIBUTING.md](CONTRIBUTING.md).
> For the roadmap and audit log, see [TODO.md](TODO.md).

## Overview

The Android UI MCP Server is a tool that lets AI agents (Claude, Cursor,
Windsurf, etc.) control Android devices and emulators. It provides 83 MCP tools
for ADB commands, UI automation, and WebView/Playwright automation.

The application uses a **single-process Tauri v2 architecture** with native IPC.
**The Tauri app IS the backend.**

Two binaries:

- **`android-ui-mcp-server-app`** — a Tauri desktop app that owns ALL backend
  state: `AppRuntime` (`ToolRegistry`, `Diagnostics`, `EmulatorCache`,
  `ScrcpySessionManager`), the MCP TCP listener, the system tray, and the
  application lifecycle.
- **`android-mcp-proxy`** — a tiny standalone binary that AI clients spawn per
  session. It bridges stdio ↔ authenticated localhost TCP to the Tauri app. It
  contains NO domain logic, NO ADB, NO tool registry — just byte forwarding.

```mermaid
graph TB
    subgraph "AI Clients (each spawns android-mcp-proxy)"
        AC1["Claude Code"]
        AC2["Cursor"]
        AC3["Windsurf"]
    end

    AC1 -->|"stdio (JSON-RPC)"| PX1["android-mcp-proxy #1"]
    AC2 -->|"stdio (JSON-RPC)"| PX2["android-mcp-proxy #2"]
    AC3 -->|"stdio (JSON-RPC)"| PX3["android-mcp-proxy #3"]

    PX1 -->|"authenticated TCP<br/>(127.0.0.1)"| HOST
    PX2 -->|"authenticated TCP<br/>(127.0.0.1)"| HOST
    PX3 -->|"authenticated TCP<br/>(127.0.0.1)"| HOST

    subgraph "android-ui-mcp-server-app (single Tauri process)"
        HOST["MCP TCP listener<br/>(JSON-RPC 2.0)"]
        REG["ToolRegistry<br/>(83 tools + per-serial mutex)"]
        DIAG["Diagnostics<br/>(broadcast bus)"]
        EMU["EmulatorCache"]
        SCRPY["ScrcpySessionManager"]
        TRAY["Tray + lifecycle"]
        ADAPTER["Tauri adapter<br/>(commands.rs)"]
        APPBUS["AppEvent broadcast<br/>(tokio::sync::broadcast)"]

        HOST --> REG
        HOST --> DIAG
        ADAPTER --> APPBUS
        DIAG --> APPBUS
        EMU --> APPBUS
    end

    subgraph "React WebView (Tauri frontend)"
        FE["React app"]
        REDUCER["useUiEvents reducer<br/>(gap detection)"]
        PREVIEW["LivePreviewSection"]
    end

    FE -->|"invoke (request/response)"| ADAPTER
    ADAPTER -->|"Channel&lt;UiEvent&gt;<br/>(push events)"| REDUCER
    ADAPTER -->|"Channel&lt;Vec&lt;u8&gt;&gt;<br/>(H.264 frames)"| PREVIEW
    ADAPTER -.->|"maps AppEvent → UiEvent 1:1"| APPBUS

    HOST -->|"ADB / scrcpy / CDP"| DEVICE["Android Device / Emulator"]
    TRAY -->|"coordinated shutdown"| HOST
```

## 1. Single Tauri Process

`android-ui-mcp-server-app` is the sole owner of all backend state. The
`AppRuntime` struct (`src-tauri/src/commands.rs`) bundles every shared resource:

| Field | Type | Purpose |
|-------|------|---------|
| `registry` | `Arc<ToolRegistry>` | 83 MCP tools + per-serial mutex |
| `diagnostics` | `Arc<Diagnostics>` | Snapshot, ADB runtime, log/event bus publisher |
| `emulators` | `EmulatorCache` | AVD list (broadcast-based) |
| `scrcpy` | `Arc<ScrcpySessionManager>` | Live preview H.264 sessions |
| `lifecycle` | `DaemonLifecycle` | Connection counter + shutdown flag |
| `cancel` | `CancellationToken` | Shared cancellation for all background tasks |

`AppRuntime::new()` is called once from the Tauri `setup` hook
(`src-tauri/src/lib.rs`). It initializes the diagnostics logger, starts the
transport-neutral broadcasters (snapshot, emulator), and registers the runtime
as Tauri-managed state.

The MCP TCP listener is started immediately after setup via
`start_mcp_host()`, which spawns `run_mcp_tcp_listener()` on the Tauri async
runtime.

## 2. Thin Proxy

`android-mcp-proxy` (`crates/android-mcp-proxy/src/main.rs`) is a minimal
stdio ↔ TCP bridge. One process is spawned per AI client session. Its only job:

1. Read the discovery file (`android-mcp-host.json`).
2. Validate the protocol version, PID, port, instance ID, and token.
3. Connect to `127.0.0.1:{port}`.
4. Send a line-delimited JSON handshake with the token.
5. On `{"ok": true}` reply, pipe bytes bidirectionally via `tokio::io::copy`.

When no usable host is present, the proxy first launches the companion
`android-ui-mcp-server` binary installed next to it and waits up to ten seconds
for the host to write fresh discovery metadata. The host binary is spawned with
null standard streams so it cannot capture or keep open the MCP client's stdio
pipes. Repeated launches are harmless because the Tauri app's single-instance
lock focuses the existing instance and exits the duplicate.

The proxy contains zero MCP logic, zero ADB calls, and zero tool definitions.
It exits when either direction hits EOF (using `tokio::select!`), with a
half-close on stdin EOF so the host can finish pending responses.

## 3. Native IPC

The React frontend communicates with the backend exclusively via Tauri's native
IPC. No `fetch`, no `WebSocket`, no global Tauri event bus.

| Channel | Direction | Usage |
|---------|-----------|-------|
| `invoke` | FE → BE | Short request/response commands (`get_bootstrap`, `ui_command`, `inject_touch`, `start_live_preview`, `list_tools`, etc.) |
| `Channel<UiEvent>` | BE → FE | Single typed event stream — snapshots, logs, ADB progress, emulator updates, install progress, server state. Frontend subscribes once via `subscribe_ui_events`. |
| `Channel<Vec<u8>>` | BE → FE | Binary live preview — H.264 frames (base64-encoded through Tauri's JSON IPC layer) |

All `#[tauri::command]` handlers are defined in `src-tauri/src/commands.rs` and
registered in the `invoke_handler` in `src-tauri/src/lib.rs`.

## 4. AppEvent Bus

`AppEvent` (`crates/mcp-server/src/app_event.rs`) is a transport-neutral enum
published via `tokio::sync::broadcast`. Domain services (`Diagnostics`,
`EmulatorCache`) publish `AppEvent` values without knowing about Tauri or
any specific transport.

The Tauri adapter (`src-tauri/src/commands.rs`) subscribes to the broadcast
receiver inside `subscribe_ui_events` and maps each `AppEvent` 1:1 to a `UiEvent`
via `UiEvent::from_app_event()`. The `UiEvent` is then sent over the Tauri
`Channel<UiEvent>` to the frontend.

```
Diagnostics / EmulatorCache
  └─ broadcast::Sender<AppEvent>
       └─ subscribe_ui_events (Tauri adapter)
            └─ UiEvent::from_app_event(AppEvent)
                 └─ Channel<UiEvent> → React reducer
```

`AppEvent` variants: `Snapshot`, `Log`, `AdbRuntimeUpdate`, `AdbDownloadProgress`,
`EmulatorsUpdate`, `ImageInstallProgress`, `ServerState`. Each maps directly to a
`UiEvent` variant with the same payload.

## 5. Discovery

The Tauri host writes an authenticated discovery metadata file so that proxy
processes can find and connect to it securely.

**File:** `android-mcp-host.json` in the per-user app-data directory:
- **Windows:** `%LOCALAPPDATA%\AndroidMCPServer\`
- **macOS:** `~/Library/Application Support/AndroidMCPServer/`
- **Linux:** `$XDG_CONFIG_HOME/android-mcp-server/` (or `~/.config/`)

**Contents:**

```json
{
  "protocolVersion": 1,
  "pid": 12345,
  "port": 54321,
  "instanceId": "inst-abc123",
  "token": "deadbeef..."
}
```

The host generates a fresh `HostAuth` (random instance ID + token) on each
start. The listener binds an ephemeral port on `127.0.0.1`, fills in the port,
and writes the file atomically (write to `.tmp` + rename). The proxy reads the
file, validates all fields, and includes the token in its TCP handshake. The
host validates the token before accepting any MCP traffic.

The file is removed on graceful shutdown. A legacy port file
(`$TMPDIR/android-ui-mcp-server.mcp-port`) is also written and removed for
backward compatibility.

## 6. Tray + Lifecycle

The Tauri app has a system tray with `Show`, `Hide`, `MCP: running` (status),
`Restart MCP`, and `Quit`.

**Close-to-tray:** Closing the main window hides it — the app keeps running.
Only an explicit `Quit` (tray menu) triggers a coordinated shutdown.

**Coordinated shutdown** (`request_quit` in `src-tauri/src/lib.rs`):

1. `AppRuntime::request_shutdown()` — sets the `shutting_down` flag and cancels
   the shared `CancellationToken` (stops all background tasks).
2. `stop_event_tasks()` — aborts UI event forwarders and live preview readers.
3. `stop_scrcpy_sessions()` — closes ADB reverse tunnels and on-device scrcpy
   server processes.
4. Brief delay to let the MCP listener drain active calls.
5. Remove the discovery file + legacy port file.
6. `app.exit(0)`.

The **global ADB server is NOT killed** — only resources started by this app.

**Restart MCP** (tray menu): cancels the current listener, then spawns a new one
with a fresh auth token. Active proxy connections are dropped; proxies
reconnect via the rewritten discovery file.

**Single-instance lock:** `tauri-plugin-single-instance` ensures only one app
instance runs. Subsequent launches focus the existing window and quit.

## 7. Gap Detection

The frontend reducer (`ui/src/hooks/useUiEvents.ts`) tracks a monotonic
`revision` counter embedded in `Snapshot`, `AdbRuntime`, and `ServerState`
events. When the frontend detects a gap (received revision > expected revision),
it re-fetches the full bootstrap payload via `invoke('get_bootstrap')` to
resynchronize state. This handles cases where the broadcast channel lagged or
dropped events.

## Components

### `crates/mcp-server/` — Domain Library

The core Rust library. Pure domain logic with no Tauri or transport dependencies.

- **`app_event.rs`** — `AppEvent` enum + broadcast bus (transport-neutral).
- **`json_rpc.rs`** — Generic JSON-RPC 2.0 handler (used for both stdio and TCP).
- **`daemon.rs`** — MCP TCP listener, discovery file, auth handshake,
  `DaemonLifecycle` (connection counter + shutdown flag), `HostAuth` metadata.
- **`diagnostics.rs`** — `Diagnostics`, `Snapshot`, `AdbRuntime`, event bus
  publisher.
- **`adb/`** — ADB manager (`adb_client` crate wrapper).
- **`emulator/`** — AVD manager + `EmulatorCache` (broadcast-based).
- **`playwright/`** — Playwright controller (CDP-based).
- **`scrcpy/`** — Scrcpy live preview (H.264 streaming + touch input).
- **`tools/`** — 83 MCP tool implementations (struct-based, one per file).
  - `tools/adb/` — 22 ADB tools
  - `tools/ui/` — 32 UI tools
  - `tools/pw/` — 28 Playwright/WebView tools
  - `tools/diag/` — 1 diagnostics tool (server-internal log stream)
- **`webview/`** — WebView session manager (CDP bridge via ADB).
- **`setup/`** — MCP client config file writing.

### Shared utilities — merged into `crates/mcp-server/`

Process spawning, MCP client detection and test utilities now live inside the
domain library (`process.rs`, `setup/mcp_clients.rs`, `testutil/`). The former
`mcp-common` crate no longer exists.

### `crates/android-mcp-proxy/` — Thin Proxy Binary

Reads the discovery file, validates it, lazily starts the adjacent Tauri host
when needed, connects to it, performs the token handshake, and bridges stdio ↔
TCP bytes. No domain logic.

### `src-tauri/` — Tauri Desktop App

The adapter layer that ties the domain library to the Tauri runtime:

- **`lib.rs`** — Tauri app builder, tray menu, MCP host start, lifecycle
  (close-to-tray, coordinated quit, restart MCP).
- **`commands.rs`** — `AppRuntime` struct, all `#[tauri::command]` handlers,
  `UiEvent` enum + `from_app_event` mapping, live preview channel management.
- **`main.rs`** — Entry point (`windows_subsystem` attribute + `run()`).

### `ui/src/` — React Frontend

TypeScript React app loaded by Tauri's WebView:

- **`nativeClient.ts`** — Single source of `@tauri-apps/api` imports
  (`invoke` + `Channel`).
- **`hooks/useUiEvents.ts`** — Subscribes to `Channel<UiEvent>`, single reducer
  with gap detection → resync via `get_bootstrap`.
- **`components/LivePreviewSection.tsx`** — Native `Channel<Vec<u8>>` live
  preview (no WebSocket).

### Distribution

The legacy custom installer was removed. macOS distribution is a single
universal zip containing `Android UI MCP Server.app` and `android-mcp-proxy`;
the private `b2bc-devkit/homebrew-tap` cask installs both artifacts.

## Per-Serial Mutex

When two AI agents call `ui_click` on the same device concurrently, the
`ToolRegistry` serializes them via a per-serial `tokio::sync::Mutex`. Read-only
tools (screenshot, getTree, devices) bypass the lock.

```mermaid
sequenceDiagram
    participant Agent1 as Claude (via proxy)
    participant Agent2 as Cursor (via proxy)
    participant Reg as ToolRegistry
    participant Lock as Mutex<()> [serial=emulator-5554]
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

47 state-mutating tools are serialized per-device across UI, ADB, and
Playwright categories.
