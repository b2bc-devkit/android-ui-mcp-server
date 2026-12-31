# adb_hot_reload

Hot reload a rebuilt APK, preserving app data and permissions.

## Description

Installs the new APK over the existing installation (keeping app data and permissions), then stops and relaunches the app. This is faster than a full reinstall and avoids losing user data or having to re-grant permissions.

The tool caches the last used `apkPath` and `packageName` in-memory for the lifetime of the MCP server session. On repeated calls within the same session you can omit both and the cached values will be reused — just call `adb_hot_reload` with no args after the first call.

## Parameters

<!-- TOOL_PARAMETERS_START -->
| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| apkPath | string |  | Local path to the rebuilt APK. Optional after the first call — the last used path per package is cached for the server session |
| package | string |  | Package name to reload. Optional after the first call — the last used package is cached for the server session |
| serial | string |  | Optional device serial to target when multiple Android devices are connected |
<!-- TOOL_PARAMETERS_END -->

## Notes

- If the app has not been installed yet, the tool falls back to a fresh install.
- Caching only lasts for the current MCP server session; restart the server to reset.

## Examples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp"
}
```
<!-- TOOL_EXAMPLES_END -->
