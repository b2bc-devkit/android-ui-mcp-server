# adb_logcat

View raw logs from the connected Android device.

## Description

Retrieves recent logcat output, optionally filtered by log level, package name, or a logcat filter spec. When `packageName` is provided and `strict` is `true`, only logs from that app's PID are returned.

## Parameters

<!-- TOOL_PARAMETERS_START -->
| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| count | number |  | Number of recent log lines to retrieve (default 100) |
| filter | string |  | Optional logcat filter spec (e.g. '*:E' or 'ActivityManager:I') |
| serial | string |  | Optional device serial to target when multiple Android devices are connected |
<!-- TOOL_PARAMETERS_END -->

## Filter Examples

| Filter | Meaning |
|--------|---------|
| `*:E` | Only error-level and above from any tag |
| `MyTag:D *:S` | Debug from `MyTag`, silence everything else |
| `ActivityManager:I *:S` | Info from ActivityManager only |

## Examples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "count": 100,
  "filter": "*:E"
}
```
<!-- TOOL_EXAMPLES_END -->
