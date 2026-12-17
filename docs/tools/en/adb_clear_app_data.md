# adb_clear_app_data

Clear an app's user data and cache using `adb shell pm clear`.

## Description

Equivalent to going to **Settings → Apps → [App] → Clear Storage**. The app is reset to its factory state: all files, databases, SharedPreferences, and cache are deleted. The app is not uninstalled; it remains installed with no user data.

## Parameters

<!-- TOOL_PARAMETERS_START -->
| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| package | string | ✓ | Package name whose data should be cleared |
| serial | string |  | Optional device serial to target when multiple Android devices are connected |
<!-- TOOL_PARAMETERS_END -->

## Notes

- This action is irreversible — all app data will be permanently deleted.
- The app will not be stopped before clearing; Android handles this automatically.

## Examples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp"
}
```
<!-- TOOL_EXAMPLES_END -->
