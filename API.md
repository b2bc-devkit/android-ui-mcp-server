# Native Tauri IPC API Reference

The Android UI MCP Server is a **Tauri v2 desktop app** — the app IS the backend.
There is no HTTP server, no Socket.IO, no WebSocket, and no separate daemon. The
React frontend communicates with the Rust backend exclusively through Tauri's
**native IPC**.

## Two IPC mechanisms

| Mechanism | Direction | Tauri API | Usage |
|-----------|-----------|-----------|-------|
| **`invoke`** | Frontend → Backend (request/response) | `@tauri-apps/api/core` → `invoke()` | Short commands: bootstrap, wizard actions, ADB control, emulator management, live preview control, shutdown. |
| **`Channel<T>`** | Backend → Frontend (push stream) | `@tauri-apps/api/core` → `new Channel()` | Continuous event streams: `Channel<UiEvent>` for all UI updates, `Channel<LivePreviewFrame>` for H.264 video frames. |

The frontend's single import surface is [`ui/src/nativeClient.ts`](ui/src/nativeClient.ts),
which wraps every `invoke` call and channel subscription.

---

## Commands (`invoke`)

All commands are `#[tauri::command]` functions registered in
[`src-tauri/src/lib.rs`](src-tauri/src/lib.rs) via `tauri::generate_handler!`.
Every command returns `Result<T, String>` — on error the `invoke` promise rejects
with the error string (see [Error handling](#error-handling)).

### Bootstrap & state

#### `get_bootstrap`

```rust
async fn get_bootstrap(state: State<'_, AppRuntime>) -> Result<serde_json::Value, String>
```

**Frontend method:** `nativeClient.getBootstrap()`

Returns the initial payload for the admin UI. Called once on page load.

**Returns:** `BootstrapPayload`

```typescript
interface BootstrapPayload {
  qrImageDataUrl: string;       // data: URL for the QR code image
  serviceName: string;          // mDNS service name
  adb?: {
    installed: boolean;
    version?: string;
    message?: string;
  };
  diagnostics: Snapshot;        // full diagnostic snapshot
}
```

---

#### `subscribe_ui_events`

```rust
async fn subscribe_ui_events(
    state: State<'_, AppRuntime>,
    channel: Channel<UiEvent>,
) -> Result<(), String>
```

**Frontend method:** `nativeClient.subscribeUiEvents(onEvent)`

Subscribes to the single push event stream. The backend immediately sends an
initial `snapshot` and `adbRuntime` event (stamped with the bus's current
revision, so the forwarded stream continues contiguously) so the frontend has
data before any subsequent `AppEvent` fires, then forwards every event from the
transport-neutral event bus. See [Events](#events-channeluievent).

**Arguments:**

| Name | Type | Description |
|------|------|-------------|
| `channel` | `Channel<UiEvent>` | Created by the frontend via `new Channel<UiEvent>()`. The `channel.onmessage` callback receives each `UiEvent`. |

**Returns:** `void` (the stream lives until the channel closes or the app shuts down)

---

#### `get_snapshot`

```rust
async fn get_snapshot(state: State<'_, AppRuntime>) -> Result<Snapshot, String>
```

**Frontend method:** `nativeClient.getSnapshot()`

Returns the current diagnostic snapshot on demand (outside the event stream).

**Returns:** [`Snapshot`](#snapshot-type)

---

#### `get_adb_runtime`

```rust
async fn get_adb_runtime(state: State<'_, AppRuntime>) -> Result<AdbRuntime, String>
```

**Frontend method:** `nativeClient.getAdbRuntime()`

Returns the current ADB runtime info on demand.

**Returns:** [`AdbRuntime`](#adbruntime-type)

---

#### `list_tools`

```rust
async fn list_tools(state: State<'_, AppRuntime>) -> Result<Vec<ToolSummary>, String>
```

**Frontend method:** `nativeClient.listTools()`

Returns a sorted list of all registered MCP tools (name + description).

**Returns:**

```typescript
interface ToolSummary {
  name: string;
  description: string;
}
```

---

### UI command passthrough

#### `ui_command`

```rust
async fn ui_command(
    state: State<'_, AppRuntime>,
    request: UiRequest,
) -> Result<serde_json::Value, String>
```

**Frontend methods:**
- `nativeClient.command(operation, payload)` — returns `Promise<json>`
- `nativeClient.commandText(operation, payload)` — same invoke, typed as `Promise<string>`

A single passthrough command that dispatches domain operations by `operation`
string. The `payload` is an arbitrary JSON object whose shape depends on the
operation.

**Arguments:**

```rust
struct UiRequest {
    operation: String,
    payload: serde_json::Value,  // default: null
}
```

```typescript
// Frontend invocation:
invoke('ui_command', { request: { operation: "...", payload: { ... } } })
```

**Supported operations (grouped by domain):**

##### Setup / wizard

| Operation | Payload | Returns | Description |
|-----------|---------|---------|-------------|
| `setup.detect` | — | `SetupClient[]` | Detect installed MCP clients (Claude, Cursor, Windsurf, …). |
| `setup.apply` | `{ ids: string[], command?: string, name?: string }` | `SetupResult[]` | Write MCP server config to selected clients. |
| `wizard.transport` | `{ transport: "usb" \| "wifi" }` | `{ success, transport }` | Set transport choice. USB → `waiting-manual-fallback` phase; WiFi → `waiting-pairing-method`. |
| `wizard.pairing_method` | `{ method: "qr" \| "manual" }` | `{ success, method }` | Set pairing method. QR → `discovering-pairing-endpoint`; manual → `pairing`. |
| `wizard.usb_connect` | — | `{ success }` | Connect to USB device (`adb reconnect offline`). |
| `wizard.connect` | `{ connectIp: string, connectPort: number }` | `{ success }` | Connect to a device over WiFi. |
| `wizard.pair_manual` | `{ pairingIp: string, pairingPort: number, pairingCode: string }` | `{ success }` | Pair with a device using manual pairing code. |
| `wizard.reset` | — | `{ success }` | Reset wizard state and disconnect. |

##### ADB control

| Operation | Payload | Returns | Description |
|-----------|---------|---------|-------------|
| `control.download_adb` | — | `{ success, message }` | Download + extract platform-tools, start ADB server. Emits `adbDownloadProgress` events. |
| `control.stop` | — | `{ success, message }` | Kill the ADB server. |
| `control.restart` | — | `{ success, message, details }` | Restart the ADB server. |
| `control.log.clear` | — | `{ success }` | Clear the diagnostic log buffer. |

##### Session management

| Operation | Payload | Returns | Description |
|-----------|---------|---------|-------------|
| `control.session.disconnect` | `{ id: string }` | `{ success }` | Disconnect a specific ADB session (`host:port`) without suppressing rediscovery. |
| `control.session.reconnect` | `{ id: string }` | `{ success }` | Reconnect a disconnected session. |
| `control.session.kill` | `{ id: string }` | `{ success }` | Kill session and mark as manually disconnected (prevents auto-reconnect). `control.session.kill_no_reconnect` is a legacy alias. |
| `control.session.reconnect_endpoint` | `{ connectIp: string, connectPort: number }` | `{ success, message }` | Reconnect to a specific IP:port endpoint. |
| `agent.disconnect` / `control.agent.disconnect` | `{ id: string }` | `{ success }` | Disconnect an AI agent from the MCP server. |

##### Emulators

| Operation | Payload | Returns | Description |
|-----------|---------|---------|-------------|
| `emulators.list` | — | `{ success, avds, error? }` | List all AVDs (refreshes cache if empty). |
| `emulators.refresh` | — | `{ success, avds, error? }` | Refresh the AVD cache from `avdmanager`. Emits `emulatorsUpdate`. |
| `emulators.create` | `{ name: string, package: string, device?: string }` | `{ success }` | Create a new AVD. `device` defaults to `pixel_5`. |
| `emulators.start` | `{ name: string }` | `{ success, message }` | Start an emulator by AVD name. |
| `emulators.stop` | `{ serial: string }` | `{ success }` | Stop a running emulator by serial. |
| `emulators.rename` | `{ name: string, newName: string }` | `{ success }` | Rename an AVD. |
| `emulators.delete` | `{ name: string }` | `{ success }` | Delete an AVD. |
| `emulators.images` | — | `{ success, images }` | List available system images. |
| `emulators.images.install` | `{ imagePath: string }` (or `package`) | `{ success }` | Install a system image. Emits `imageInstallProgress` events. |
| `emulators.devices` | — | `{ success, devices }` | List device profile IDs. |

##### Documentation

| Operation | Payload | Returns | Description |
|-----------|---------|---------|-------------|
| `readme` | `{ lang?: string }` | `string` (JSON-encoded) | Localized README markdown. Falls back to `en`. |
| `tools.docs` | `{ name: string, locale?: string }` | `string` (JSON-encoded) | Markdown docs for a specific MCP tool. Falls back to `en`. |

---

### Live preview

#### `start_live_preview`

```rust
async fn start_live_preview(
    state: State<'_, AppRuntime>,
    serial: String,
    channel: Channel<LivePreviewFrame>,
) -> Result<LivePreviewInfo, String>
```

**Frontend method:** `nativeClient.startLivePreview(serial, onFrame)`

Starts a scrcpy live preview session for the given device serial and streams
raw H.264 NAL units over a binary `Channel<LivePreviewFrame>`. One session per
serial; calling again for the same serial is a no-op (returns the existing
session's resolution). The session stops automatically when the channel closes
or the app shuts down.

**Arguments:**

| Name | Type | Description |
|------|------|-------------|
| `serial` | `String` | Device serial exactly as reported by adb. mDNS serials may contain spaces, punctuation and non-ASCII text; empty strings and control characters are rejected. |
| `channel` | `Channel<LivePreviewFrame>` | Created via `new Channel<LivePreviewFrame>()`. |

**Returns:** `LivePreviewInfo`

```typescript
interface LivePreviewInfo {
  width: number;
  height: number;
}
```

See [Live preview](#live-preview-channellivepreviewframe) for frame details.

---

#### `stop_live_preview`

```rust
async fn stop_live_preview(state: State<'_, AppRuntime>, serial: String) -> Result<(), String>
```

**Frontend method:** `nativeClient.stopLivePreview(serial)`

Stops the live preview session for the given serial. Safe to call when no
session is active (no-op).

---

#### `inject_touch`

```rust
async fn inject_touch(
    state: State<'_, AppRuntime>,
    serial: String,
    input: TouchInput,
) -> Result<(), String>
```

**Frontend method:** `nativeClient.injectTouch(serial, input)`

Injects a touch event into the active scrcpy session. `move` events are
coalesced client-side via `requestAnimationFrame`; `down`/`up`/`cancel` are
sent immediately.

**Arguments:**

| Name | Type | Description |
|------|------|-------------|
| `serial` | `String` | Device serial. |
| `input` | `TouchInput` | Touch event (see below). |

```typescript
interface TouchInput {
  action: 'down' | 'move' | 'up' | 'cancel';
  x: number;   // normalized 0..1
  y: number;   // normalized 0..1
}
```

---

#### `inject_back`

```rust
async fn inject_back(state: State<'_, AppRuntime>, serial: String) -> Result<(), String>
```

**Frontend method:** `nativeClient.injectBack(serial)`

Sends a "back" key event to the active scrcpy session.

---

### App lifecycle

#### `request_app_shutdown`

```rust
async fn request_app_shutdown(state: State<'_, AppRuntime>) -> Result<(), String>
```

**Frontend method:** `nativeClient.requestShutdown()`

Initiates a coordinated graceful shutdown: cancels all background tasks, stops
scrcpy sessions, removes discovery files, then exits. Only the first caller
triggers shutdown; subsequent calls are no-ops.

> **Tray-only actions:** `show_main_window`, `hide_main_window`,
> `restart_mcp_host`, and `request_quit` are handled internally by the tray
> menu in [`src-tauri/src/lib.rs`](src-tauri/src/lib.rs). They are **not**
> exposed as `invoke` commands — the frontend controls shutdown via
> `request_app_shutdown` above.

---

## Events (`Channel<UiEvent>`)

All push updates flow through a single `Channel<UiEvent>` subscribed via
`subscribe_ui_events`. `UiEvent` is a tagged union serialized as:

```json
{ "type": "<variant>", "data": { ... } }
```

The `type` field is the discriminator; `data` holds the variant payload. This
matches the frontend's discriminated union in
[`ui/src/nativeClient.ts`](ui/src/nativeClient.ts):

```typescript
type UiEvent =
  | { type: 'snapshot'; data: { revision: number; snapshot: Snapshot } }
  | { type: 'adbRuntime'; data: { revision: number; runtime: AdbRuntime } }
  | { type: 'serverState'; data: { revision: number; state: string } }
  | { type: 'log'; data: { line: string } }
  | { type: 'adbDownloadProgress'; data: { stage: string; message: string; progress: number } }
  | { type: 'emulatorsUpdate'; data: { success: boolean; avds: EmulatorAvd[]; error?: string } }
  | { type: 'imageInstallProgress'; data: { type: 'progress' | 'done' | 'error'; package: string; line?: string; error?: string } }
```

### Variants

#### `snapshot`

Full diagnostic snapshot. Emitted every ~2 seconds by the broadcaster, on
demand after a lag recovery, and as the initial event on subscription
(stamped with the bus's current revision).

```json
{
  "type": "snapshot",
  "data": {
    "revision": 42,
    "snapshot": { /* Snapshot */ }
  }
}
```

#### `adbRuntime`

ADB runtime info changed (e.g. after ADB download completes or server
restarts).

```json
{
  "type": "adbRuntime",
  "data": {
    "revision": 7,
    "runtime": { /* AdbRuntime */ }
  }
}
```

#### `serverState`

Server lifecycle state change (e.g. `"stopping"` when shutdown begins).

```json
{
  "type": "serverState",
  "data": {
    "revision": 3,
    "state": "stopping"
  }
}
```

#### `log`

Single log line appended to the diagnostics console.

```json
{
  "type": "log",
  "data": { "line": "ADB server started on port 5037" }
}
```

#### `adbDownloadProgress`

Progress during ADB platform-tools download.

```json
{
  "type": "adbDownloadProgress",
  "data": {
    "stage": "downloading",
    "message": "Downloaded 1048576 / Some(5242880)",
    "progress": 20
  }
}
```

Stages: `downloading`, `done`, `error`.

#### `emulatorsUpdate`

Emulator list changed (after a refresh or create/delete/start/stop/rename).

```json
{
  "type": "emulatorsUpdate",
  "data": {
    "success": true,
    "avds": [
      {
        "id": "Pixel_5_API_34",
        "name": "Pixel_5_API_34",
        "path": "...",
        "target": "Android 14",
        "apiLevel": "34",
        "tag": "google_apis",
        "tagAbi": "x86_64",
        "abi": "x86_64",
        "skin": "...",
        "sdcard": "..."
      }
    ]
  }
}
```

`error` is omitted when `success` is `true`.

#### `imageInstallProgress`

System image install progress (streamed from `sdkmanager`).

```json
{
  "type": "imageInstallProgress",
  "data": {
    "type": "progress",
    "package": "system-images;android-34;google_apis;x86_64",
    "line": "[==========] 50%"
  }
}
```

`type` (inside `data`): `"progress"`, `"done"`, `"error"`. `line` is present on
`progress`; `error` is present on `error`.

### Revision & gap detection

The `snapshot`, `adbRuntime`, and `serverState` variants carry a `revision`
field — a monotonic counter incremented by the `Diagnostics` event bus on each
publish. The frontend tracks the last-seen revision and detects gaps (e.g.
when the broadcast channel reports a `Lagged` error). On a lag, the backend
automatically re-sends a fresh `snapshot` + `adbRuntime` stamped with the
current revision, which resyncs the frontend without tripping gap detection.

---

## Live preview (`Channel<Vec<u8>>`)

A separate binary channel for H.264 video frames, created per device serial via
`start_live_preview`. Any number of channels can be active at once — the
backend keeps one scrcpy session per serial and one forwarding pump per
channel, so multiple devices can stream side by side. A second
`start_live_preview` for an already-streaming serial reuses the session but
supersedes (cancels) the earlier pump.

Each channel message is one raw binary frame (`InvokeResponseBody::Raw`,
arriving as `ArrayBuffer`/`Uint8Array`/`number[]` depending on the WebView):

```
[kind, keyframe, ...annexB]
```

- `kind` = 0 → codec-config packet (H.264 SPS+PPS); `keyframe` byte is unused.
- `kind` = 1 → video data packet; `keyframe` = 1 marks an IDR frame.
- `kind` = 2 → end-of-stream marker (single byte, no payload): the session
  ended permanently — user stopped, device disconnected, or a queued stop
  landed mid-start. The frontend marks the preview stopped.

The frontend feeds `kind` 0/1 payloads to
`@yume-chan/scrcpy-decoder-webcodecs` (`configuration` vs `data` chunks).

Touch and back-key input are **not** sent over this channel — they use separate
`invoke` commands (`inject_touch`, `inject_back`).

---

## Error handling

Every `#[tauri::command]` returns `Result<T, String>`. When the Rust side
returns `Err(message)`, the Tauri IPC layer rejects the frontend's `invoke`
promise with that string. The frontend handles errors via standard `Promise`
rejection (`.catch()` or `try/catch` with `await`).

Common error strings:

| Error | Cause |
|-------|-------|
| `"Application is shutting down"` | Command called after shutdown began. |
| `"Invalid serial format"` | Serial is empty or contains control characters. |
| `"Invalid locale"` / `"Invalid tool name"` | Path-traversal validation failed. |
| `"{key} is required"` | Missing required payload field. |
| `"Unsupported native UI operation: {op}"` | Unknown `ui_command` operation. |

---

## MCP TCP protocol (proxy ↔ host)

AI clients (Claude, Cursor, Windsurf, …) spawn `android-mcp-proxy`, a tiny
stdio ↔ TCP bridge. The proxy reads a discovery metadata file, connects to the
Tauri app's MCP TCP listener on `127.0.0.1` (ephemeral port), authenticates,
then bridges JSON-RPC 2.0 lines bidirectionally.

### Discovery file

The Tauri host writes an authenticated discovery metadata file at startup:

| Platform | Path |
|----------|------|
| Windows | `%LOCALAPPDATA%\AndroidMCPServer\android-mcp-host.json` |
| macOS | `~/Library/Application Support/AndroidMCPServer/android-mcp-host.json` |
| Linux | `$XDG_CONFIG_HOME/android-mcp-server/android-mcp-host.json` (or `~/.config/...`) |

**Contents** (`HostAuth`, camelCase JSON + trailing newline):

```json
{
  "protocolVersion": 1,
  "pid": 12345,
  "port": 54321,
  "instanceId": "550e8400-e29b-41d4-a716-446655440000",
  "token": "a1b2c3d4e5f6..."
}
```

| Field | Type | Description |
|-------|------|-------------|
| `protocolVersion` | `u32` | Handshake protocol version (currently `1`). |
| `pid` | `u32` | OS process ID of the Tauri host. |
| `port` | `u16` | Ephemeral TCP port the MCP listener is bound to. |
| `instanceId` | `string` | Random UUID v4; verified during handshake. |
| `token` | `string` | 32-byte random hex string; verified during handshake. |

The file is written atomically (temp file + rename) and removed on graceful
shutdown.

### Authenticated handshake

**1. Proxy → Host (hello line):**

The proxy sends a single JSON line (terminated by `\n`):

```json
{
  "type": "android-mcp-proxy",
  "protocolVersion": 1,
  "pid": 67890,
  "instanceId": "550e8400-e29b-41d4-a716-446655440000",
  "token": "a1b2c3d4e5f6..."
}
```

**2. Host → Proxy (reply line):**

The host verifies `type`, `token` (constant-time comparison), and `instanceId`.
On success it replies:

```json
{ "ok": true, "protocolVersion": 1, "instanceId": "550e8400-..." }
```

On failure the host drops the connection without replying.

**3. JSON-RPC 2.0 traffic:**

After the handshake, the TCP stream carries line-delimited JSON-RPC 2.0
messages bidirectionally — identical to a stdio MCP session. The proxy forwards
bytes between the AI client's stdio and the TCP stream without interpreting
them (the handshake is the only line the proxy processes).

### Timeout

The host enforces a 5-second timeout on the proxy handshake. The proxy enforces
a 5-second timeout waiting for the host's reply.

---

## Types

### `Snapshot`

```typescript
interface Snapshot {
  phase: SetupPhase;
  statusLevel: 'info' | 'warn' | 'error';
  statusMessage: string;
  elapsedMs: number;
  timeoutMs: number;
  logs: string[];
  highlightConnectManual: boolean;
  showConnectStep: boolean;
  transport: 'usb' | 'wifi' | null;
  pairingMethod: 'qr' | 'manual' | null;
  suggestedConnectAddress?: string;
  activeSessions: ActiveSession[];
  activeTools: ActiveTool[];
  aiAgents: AiAgent[];
  toolProgress?: ToolProgressEntry[];
}
```

`SetupPhase` is one of: `init`, `waiting-choice`, `waiting-pairing-method`,
`discovering-pairing-endpoint`, `pairing`, `discovering-connect-endpoint`,
`waiting-connect-endpoint`, `waiting-manual-fallback`, `completed`, `finished`,
`timeout`, `error`.

### `AdbRuntime`

```typescript
interface AdbRuntime {
  installed: boolean;
  version?: string;
  message?: string;
  path?: string;        // resolved filesystem path to the adb binary
  pid?: number | null;  // OS process ID of the running ADB server
  host?: string;        // ADB server host (default 127.0.0.1)
  port?: number;        // ADB server port (default 5037)
}
```

### `EmulatorAvd`

```typescript
interface EmulatorAvd {
  id: string;
  name: string;
  path?: string;
  target?: string;
  apiLevel?: string;
  tag?: string;
  tagAbi?: string;
  abi?: string;
  skin?: string;
  sdcard?: string;
}
```

### `ActiveSession`

```typescript
interface ActiveSession {
  id: string;
  transport: 'usb' | 'wifi' | 'emulator';
  state: 'connected' | 'pending';
  source?: 'wizard' | 'detected';
  label: string;
  serial?: string;
  endpoint?: string;
  online?: boolean;
  disconnectedManually?: boolean;
  model?: string;
  product?: string;
  device?: string;
  adbPath?: string;
  isEmulator?: boolean;
}
```
