# adb_set_permission

Grant or revoke an Android runtime permission for an installed app.

## Description

Uses `adb shell pm grant/revoke <package> <permission>` under the hood. The permission must be declared in the app's `AndroidManifest.xml`. This tool only works for `dangerous`-type permissions (runtime permissions); normal and signature permissions cannot be changed this way.

## Parameters

<!-- TOOL_PARAMETERS_START -->
| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| action | string | ✓ | Either 'grant' or 'revoke' |
| package | string | ✓ | Package name of the app |
| permission | string | ✓ | Permission to grant or revoke (e.g. 'android.permission.CAMERA') |
| serial | string |  | Optional device serial to target when multiple Android devices are connected |
<!-- TOOL_PARAMETERS_END -->

## Examples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp",
  "permission": "android.permission.CAMERA",
  "action": "grant"
}
```
<!-- TOOL_EXAMPLES_END -->
