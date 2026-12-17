# diag_logs

Read the MCP server's own internal diagnostic logs — the same stream shown in the Diagnostics panel of the admin UI.

## Description

Returns recent lines from the server's internal log ring buffer (up to 1000 lines are retained). This is the server's own runtime output: wireless pairing and mDNS discovery, adb-server health and restarts, scrcpy live-preview and UIAutomator2 lifecycle, emulator tracking, MCP client connections and tool dispatch tracing.

Use this tool to troubleshoot the server itself — why pairing failed, whether a device was discovered, what happened during a tool call. For logs **from the Android device** use `adb_logcat` or `adb_app_logs` instead.

Each line is self-describing in the form `[<rfc3339 timestamp>] [<LEVEL>] <message>`, where message text usually starts with a bracketed component tag such as `[ADB]`, `[DAEMON]`, `[SCRCPY]`, `[UIA2]`, `[EMULATOR]`, `[NET]` or `[MCP]`. A few status lines (wizard progress, terminal echoes) have no timestamp/level prefix and are treated as `info` level with the component `other`.

## Parameters

<!-- TOOL_PARAMETERS_START -->
| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| component | string |  | Canonical component tag to filter by (e.g. 'adb', 'daemon', 'scrcpy', 'uia2', 'emulator', 'net', 'diagnostics'). Component tags are the bracketed prefixes on log messages; the response's `components` field lists the tags currently present in the buffer. Use 'other' for untagged lines |
| count | number |  | Number of most recent matching lines to return (default 100, max 1000 — the buffer never retains more) |
| level | string |  | Minimum severity: 'error' returns errors only, 'warn' returns warnings and errors, and so on down to 'trace' which returns everything. Allowed values: `trace`, `debug`, `info`, `warn`, `error`. |
| search | string |  | Case-insensitive substring filter applied to the raw line (e.g. a device serial, an endpoint, 'track-devices') |
<!-- TOOL_PARAMETERS_END -->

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
