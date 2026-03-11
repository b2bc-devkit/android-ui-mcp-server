<!-- TODO: translate to Português -->
# adb_getAppInfo

Get detailed information about an installed Android app.

## Description

Returns version name, version code, install path, data directory, split APKs, and declared permissions. Uses `adb shell dumpsys package` and `adb shell pm path` under the hood.

## Parameters

| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| packageName | string | ✓ | App package name, e.g. `com.example.myapp` |
| serial | string | | Optional device serial when multiple devices are connected |

## Examples

```json
{ "packageName": "com.example.myapp" }
```
