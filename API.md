# HTTP API Reference

The Android UI MCP Server exposes a REST API and Socket.IO server for the admin
dashboard UI. The server binds to `127.0.0.1` only (no external access).

## Base URL

```
http://127.0.0.1:{port}
```

The port is written to `$TMPDIR/android-ui-mcp-server.dashboard-port` at startup.

---

## REST Endpoints

### Health & Status

#### `GET /health`
Minimal liveness probe. No authentication required.

**Response:**
```json
{
  "status": "ok",
  "version": "3.0.0",
  "uptimeMs": 123456789
}
```

#### `GET /status`
Full diagnostic snapshot (same as Socket.IO `diagnostic-snapshot` event).

**Response:** [`Snapshot`](#snapshot-type)

#### `GET /bootstrap`
Initial data for the admin UI. Called once on page load.

**Response:**
```json
{
  "qrImageDataUrl": "data:image/png;base64,...",
  "serviceName": "android-ui-mcp-server",
  "adb": {
    "installed": true,
    "version": "1.0.41",
    "message": null,
    "path": "C:\\Users\\...\\platform-tools\\adb.exe"
  },
  "diagnostics": { /* Snapshot */ }
}
```

#### `GET /readme?lang={locale}`
Localized README markdown.

**Query params:**
- `lang` — locale code (e.g. `en`, `pl`, `de`). Defaults to `en`.

**Response:** `text/markdown`

---

### Wizard Endpoints

All wizard endpoints accept JSON bodies and return `{ success: boolean, ... }`.

#### `POST /wizard/transport`
Set the transport choice (USB or WiFi).

**Body:** `{ "transport": "usb" | "wifi" }`

#### `POST /wizard/pairing-method`
Set the pairing method (QR or manual).

**Body:** `{ "method": "qr" | "manual" }`

#### `POST /wizard/pair-manual`
Pair with a device using manual pairing code.

**Body:**
```json
{
  "pairingIp": "192.168.1.17",
  "pairingPort": 39483,
  "pairingCode": "466476"
}
```

#### `POST /wizard/connect`
Connect to a device over WiFi.

**Body:**
```json
{
  "connectIp": "192.168.1.17",
  "connectPort": 41103
}
```

#### `POST /wizard/usb-connect`
Connect to a USB device (calls `adb reconnect offline`).

**Body:** none

#### `POST /wizard/reset`
Reset wizard state and disconnect all WiFi sessions.

**Body:** none

---

### Control Endpoints

#### `POST /control/stop`
Stop the ADB server.

#### `POST /control/restart`
Restart the ADB server.

#### `POST /control/shutdown`
Shut down the MCP server process.

#### `POST /control/log/clear`
Clear the diagnostic log buffer.

#### `POST /control/download-adb`
Download and extract Android platform-tools. Emits `adb-download-progress`
Socket.IO events during download.

#### `POST /control/session/disconnect`
Disconnect a specific ADB session.

**Body:** `{ "id": "192.168.1.17:41103" }`

#### `POST /control/session/reconnect`
Reconnect a disconnected ADB session.

**Body:** `{ "id": "192.168.1.17:41103" }`

#### `POST /control/session/kill`
Kill a specific ADB session (same as disconnect).

**Body:** `{ "id": "192.168.1.17:41103" }`

#### `POST /control/session/kill-no-reconnect`
Kill a session and mark it as manually disconnected (prevents auto-reconnect).

**Body:** `{ "id": "192.168.1.17:41103" }`

#### `POST /control/session/quick-reconnect`
Reconnect all offline USB devices (`adb reconnect offline`).

#### `POST /control/session/reconnect-endpoint`
Reconnect to a specific IP:port endpoint.

**Body:**
```json
{
  "connectIp": "192.168.1.17",
  "connectPort": 41103
}
```

#### `POST /control/agent/disconnect`
Disconnect an AI agent from the MCP server.

**Body:** `{ "id": "agent-uuid" }`

---

### Setup Endpoints

#### `GET /setup/detect`
Detect installed MCP clients.

**Response:** `SetupClient[]`
```json
[
  {
    "id": "claude-desktop",
    "displayName": "Claude Desktop",
    "kind": "agent",
    "installed": true,
    "configPath": "C:\\Users\\...\\Claude\\claude_desktop_config.json",
    "alreadyConfigured": false
  }
]
```

#### `POST /setup/apply`
Apply MCP server configuration to selected clients.

**Body:** `{ "ids": ["claude-desktop", "cursor"] }`

**Response:** `SetupResult[]`
```json
[
  {
    "id": "claude-desktop",
    "ok": true,
    "created": true,
    "configPath": "C:\\Users\\...\\Claude\\claude_desktop_config.json"
  }
]
```

---

### Emulator Endpoints

#### `GET /emulators`
List all Android Virtual Devices (AVDs).

**Response:**
```json
{
  "success": true,
  "emulators": [
    {
      "name": "Pixel_5_API_34",
      "path": "C:\\Users\\...\\.android\\avd\\Pixel_5_API_34.avd",
      "target": "Android 14",
      "based": "android-34",
      "tagAbi": "google_apis;x86_64",
      "running": false
    }
  ]
}
```

#### `POST /emulators`
Create a new AVD.

**Body:**
```json
{
  "name": "Pixel_5_API_34",
  "imagePath": "system-images;android-34;google_apis;x86_64",
  "device": "pixel_5"
}
```

#### `POST /emulators/{name}/start`
Start an emulator by AVD name.

#### `POST /emulators/{name}/stop`
Stop a running emulator.

#### `POST /emulators/{name}/rename`
Rename an AVD.

**Body:** `{ "newName": "Pixel_7_API_35" }`

#### `DELETE /emulators/{name}`
Delete an AVD.

#### `GET /emulators/images`
List available system images.

**Response:**
```json
{
  "success": true,
  "images": [
    {
      "path": "system-images;android-34;google_apis;x86_64",
      "apiLevel": 34,
      "label": "Android 34 (google_apis x86_64)",
      "installed": true
    }
  ]
}
```

#### `POST /emulators/images`
Install a system image.

**Body:** `{ "imagePath": "system-images;android-34;google_apis;x86_64" }`

#### `GET /emulators/devices`
List device profiles.

**Response:**
```json
{
  "success": true,
  "devices": [
    { "id": "pixel_5", "name": "Pixel 5", "manufacturer": "Google" }
  ]
}
```

---

### Tool Documentation

#### `GET /tools/{name}/docs?locale={locale}`
Get markdown documentation for a specific MCP tool.

**Path params:**
- `name` — tool name (e.g. `ui_click`, `pw_eval`, `adb_shell`)

**Query params:**
- `locale` — locale code. Defaults to `en`.

**Response:** `text/markdown`

---

### WebSocket

#### `GET /live-preview?serial={serial}`
WebSocket endpoint for live device screen preview (scrcpy H.264 stream).

---

## Socket.IO Events

The server emits the following events on the default namespace (`/`).

### `diagnostic-snapshot`
Emitted every 2 seconds with the full diagnostic snapshot.

**Payload:** [`Snapshot`](#snapshot-type)

### `diagnostic-log`
Emitted on each new log line.

**Payload:**
```json
{ "line": "ADB server started on port 5037" }
```

### `adb-download-progress`
Emitted during ADB platform-tools download.

**Payload:**
```json
{
  "stage": "downloading",
  "progress": 45,
  "message": "Downloading platform-tools r35.0.2..."
}
```

Stages: `downloading`, `done`, `error`

### `adb-runtime-update`
Emitted after ADB download completes (or when ADB server restarts) to refresh
the ADB widget in the admin UI without requiring a page reload.

**Payload:**
```json
{
  "installed": true,
  "version": "1.0.41",
  "path": "C:\\Users\\...\\platform-tools\\adb.exe",
  "pid": 12345,
  "host": "127.0.0.1",
  "port": 5037
}
```

---

## Types

### Snapshot

```typescript
interface Snapshot {
  phase: string;              // "init" | "transport" | "pairing" | "connecting" | "finished"
  statusLevel: string;        // "info" | "warn" | "error"
  statusMessage: string;
  elapsedMs: number;
  timeoutMs: number;
  logs: string[];
  highlightConnectManual: boolean;
  showConnectStep: boolean;
  transport: string | null;   // "usb" | "wifi" | null
  pairingMethod: string | null; // "qr" | "manual" | null
  suggestedConnectAddress: string | null;
  activeSessions: ActiveSession[];
  activeTools: ActiveTool[];
  aiAgents: AiAgent[];
  toolProgress: ToolProgressEntry[];
}
```

### ActiveSession

```typescript
interface ActiveSession {
  id: string;
  transport: string;          // "usb" | "wifi"
  state: string;              // "device" | "offline" | "unauthorized"
  source?: string;
  label: string;
  serial?: string;
  endpoint?: string;          // "ip:port" for WiFi sessions
  online?: boolean;
  disconnectedManually?: boolean;
}
```

### AiAgent

```typescript
interface AiAgent {
  id: string;
  label: string;
  activeInvocations: number;
  activeTools?: string[];
  inUse: boolean;
  lastSeenAt: number;         // Unix timestamp (ms)
}
```
