# ui_grant_permission

Grant a runtime permission to an app via a system dialog or ADB.

## Description

Attempts to grant a runtime permission to an app. First tries to find and click the appropriate button in a visible permission dialog. If no dialog is present, falls back to `adb shell pm grant`.

## Parameters

<!-- TOOL_PARAMETERS_START -->
| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| package | string | ✓ | Package name to grant the permission to |
| permission | string | ✓ | Permission to grant (e.g. android.permission.ACCESS_FINE_LOCATION) |
| serial | string |  | Optional device serial to target when multiple Android devices are connected |
<!-- TOOL_PARAMETERS_END -->

## Examples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp",
  "permission": "android.permission.CAMERA"
}
```
<!-- TOOL_EXAMPLES_END -->
