# adb_get_app_info

Get detailed information about an installed Android app.

## Description

Returns version name, version code, install path, data directory, split APKs, and declared permissions. Uses `adb shell dumpsys package` and `adb shell pm path` under the hood.

## Parameters

<!-- TOOL_PARAMETERS_START -->
| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| package | string | ✓ | Package name to inspect |
| serial | string |  | Optional device serial to target when multiple Android devices are connected |
<!-- TOOL_PARAMETERS_END -->

## Examples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp"
}
```
<!-- TOOL_EXAMPLES_END -->
