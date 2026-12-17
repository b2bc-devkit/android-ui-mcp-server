# adb_install

Install an APK file on the connected Android device.

## Description

Installs the given APK using `adb install`. Supports reinstalling over an existing version (keeping data) and granting all runtime permissions automatically at install time.

## Parameters

<!-- TOOL_PARAMETERS_START -->
| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| apkPath | string | ✓ | Local path to the APK file to install |
| replace | boolean |  | If true, reinstall the app keeping its data (pm install -r) |
| serial | string |  | Optional device serial to target when multiple Android devices are connected |
<!-- TOOL_PARAMETERS_END -->

## Examples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "apkPath": "/path/to/app-debug.apk"
}
```
<!-- TOOL_EXAMPLES_END -->
