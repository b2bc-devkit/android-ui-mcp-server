<!-- TODO: translate to Português -->
# adb_clearAppData

Clear an app's user data and cache using `adb shell pm clear`.

## Description

Equivalent to going to **Settings → Apps → [App] → Clear Storage**. The app is reset to its factory state: all files, databases, SharedPreferences, and cache are deleted. The app is not uninstalled; it remains installed with no user data.

## Parameters

| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| packageName | string | ✓ | Package name of the app to clear, e.g. `com.example.myapp` |
| serial | string | | Optional device serial when multiple devices are connected |

## Notes

- This action is irreversible — all app data will be permanently deleted.
- The app will not be stopped before clearing; Android handles this automatically.

## Examples

```json
{ "packageName": "com.example.myapp" }
```
