<!-- TODO: translate to Português -->
# adb_getMemoryUsage

Get memory usage statistics for an Android app.

## Description

Returns PSS (Proportional Set Size) breakdown including native heap, Dalvik heap, graphics, stack, and total memory. All values are in kilobytes.

Uses `adb shell dumpsys meminfo <packageName>` under the hood.

## Parameters

| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| packageName | string | ✓ | App package name, e.g. `com.example.myapp` |
| serial | string | | Optional device serial when multiple devices are connected |

## Examples

```json
{ "packageName": "com.example.myapp" }
```
