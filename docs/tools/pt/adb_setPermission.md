<!-- TODO: translate to Português -->
# adb_setPermission

Grant or revoke an Android runtime permission for an installed app.

## Description

Uses `adb shell pm grant/revoke <package> <permission>` under the hood. The permission must be declared in the app's `AndroidManifest.xml`. This tool only works for `dangerous`-type permissions (runtime permissions); normal and signature permissions cannot be changed this way.

## Parameters

| Parameter | Type | Required | Default | Description |
|-----------|------|----------|---------|-------------|
| packageName | string | ✓ | — | Package name of the app, e.g. `com.example.myapp` |
| permission | string | ✓ | — | Full permission name, e.g. `android.permission.CAMERA` |
| action | string | | `grant` | `grant` to allow the permission, `revoke` to deny it |
| serial | string | | — | Optional device serial when multiple devices are connected |

## Examples

```json
{
  "packageName": "com.example.myapp",
  "permission": "android.permission.CAMERA",
  "action": "grant"
}
```

```json
{
  "packageName": "com.example.myapp",
  "permission": "android.permission.READ_CONTACTS",
  "action": "revoke"
}
```
