# adb_uninstall

Uninstall an application from the connected Android device.

## Description

Removes the specified app from the device using `adb uninstall`. Optionally keeps the app's data and cache directories after uninstallation.

## Parameters

<!-- TOOL_PARAMETERS_START -->
| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| keepData | boolean |  | If true, keep data and cache directories (pm uninstall -k) |
| package | string | ✓ | Package name of the app to uninstall |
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
