<!-- TODO: translate to Português -->
# adb_logcat

View raw logs from the connected Android device.

## Description

Retrieves recent logcat output, optionally filtered by log level, package name, or a logcat filter spec. When `packageName` is provided and `strict` is `true`, only logs from that app's PID are returned.

## Parameters

| Parameter | Type | Required | Default | Description |
|-----------|------|----------|---------|-------------|
| lines | number | | 100 | Number of recent log lines to retrieve |
| filter | string | | — | Logcat filter spec, e.g. `*:E` for errors only, `MyTag:D *:S` for a specific tag |
| packageName | string | | — | Filter logs for a specific app package |
| strict | boolean | | false | When `true` and `packageName` is set, filter exclusively by the app's PID |
| serial | string | | — | Optional device serial |

## Filter Examples

| Filter | Meaning |
|--------|---------|
| `*:E` | Only error-level and above from any tag |
| `MyTag:D *:S` | Debug from `MyTag`, silence everything else |
| `ActivityManager:I *:S` | Info from ActivityManager only |

## Examples

```json
{ "lines": 200, "filter": "*:E" }
```

```json
{
  "packageName": "com.example.app",
  "strict": true,
  "lines": 500
}
```
