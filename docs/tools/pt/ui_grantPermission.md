<!-- TODO: translate to Português -->
# ui_grantPermission

Grant a runtime permission to an app via a system dialog or ADB.

## Description

Attempts to grant a runtime permission to an app. First tries to find and click the appropriate button in a visible permission dialog. If no dialog is present, falls back to `adb shell pm grant`.

## Parameters

| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| packageName | string | ✓ | Package name of the app, e.g. `com.example.myapp` |
| permission | string | ✓ | Full permission name, e.g. `android.permission.CAMERA` |
| serial | string | | Optional device serial |

## Examples

```json
{
  "packageName": "com.example.myapp",
  "permission": "android.permission.CAMERA"
}
```

```json
{
  "packageName": "com.example.myapp",
  "permission": "android.permission.ACCESS_FINE_LOCATION"
}
```
