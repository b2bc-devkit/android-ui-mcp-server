<!-- TODO: translate to Português -->
# adb_hot_reload

Hot reload a rebuilt APK, preserving app data and permissions.

## Description

Installs the new APK over the existing installation (keeping app data and permissions), then stops and relaunches the app. This is faster than a full reinstall and avoids losing user data or having to re-grant permissions.

The tool caches the last used `apkPath` and `packageName` in-memory for the lifetime of the MCP server session. On repeated calls within the same session you can omit both and the cached values will be reused — just call `adb_hot_reload` with no args after the first call.

## Parameters

| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| apkPath | string | (first call) | Path to the rebuilt APK file. Optional if previously provided — the last used path is cached automatically. |
| packageName | string | (first call) | Package name of the app. Required on first call; cached for subsequent calls. |
| serial | string | | Optional device serial when multiple devices are connected |

## Notes

- If the app has not been installed yet, the tool falls back to a fresh install.
- Caching only lasts for the current MCP server session; restart the server to reset.

## Examples

First call:
```json
{
  "apkPath": "/path/to/app/build/outputs/apk/debug/app-debug.apk",
  "packageName": "com.example.myapp"
}
```

Subsequent calls — reruns with cached path:
```json
{}
```
