# diag_logs

Read the MCP server's own internal diagnostic logs — the same stream shown in the Diagnostics panel of the admin UI.

## Description

Returns recent lines from the server's internal log ring buffer (up to 1000 lines are retained). This is the server's own runtime output: wireless pairing and mDNS discovery, adb-server health and restarts, scrcpy live-preview and UIAutomator2 lifecycle, emulator tracking, MCP client connections and tool dispatch tracing.

Use this tool to troubleshoot the server itself — why pairing failed, whether a device was discovered, what happened during a tool call. For logs **from the Android device** use `adb_logcat` or `adb_app_logs` instead.

Each line is self-describing in the form `[<rfc3339 timestamp>] [<LEVEL>] <message>`, where message text usually starts with a bracketed component tag such as `[ADB]`, `[DAEMON]`, `[SCRCPY]`, `[UIA2]`, `[EMULATOR]`, `[NET]` or `[MCP]`. A few status lines (wizard progress, terminal echoes) have no timestamp/level prefix and are treated as `info` level with the component `other`.

## Parameters

| Parameter | Type | Required | Default | Description |
|-----------|------|----------|---------|-------------|
| count | number | | 100 | Number of most recent matching lines to return (max 1000) |
| level | string | | — | Minimum severity: `trace`, `debug`, `info`, `warn` or `error`. `warn` returns warnings and errors; `error` returns errors only |
| component | string | | — | Canonical component tag filter (lowercase, e.g. `adb`, `daemon`, `scrcpy`, `uia2`, `emulator`, `net`, `diagnostics`; use `other` for untagged lines) |
| search | string | | — | Case-insensitive substring filter over the raw line (e.g. a device serial, an IP endpoint, `track-devices`) |

## Result Fields

| Field | Description |
|-------|-------------|
| lines | The matching log lines, oldest first |
| count | How many lines were returned |
| matched | Total lines matching the filters before `count` truncation |
| bufferLines | Total lines currently retained in the server buffer |
| components | Sorted list of the component tags currently present in the buffer — discovery aid for the `component` filter |

## Examples

```json
{ "count": 200, "level": "warn" }
```

```json
{ "component": "adb", "level": "error", "count": 50 }
```

```json
{ "search": "emulator-5554", "count": 100 }
```
