# adb_app_logs

Get comprehensive, categorized logs from an Android application.

## Description

Retrieves logs from multiple sources and organizes them into categories: Java/Kotlin application logs, WebView/React Native/Capacitor JavaScript console logs, native C/C++ NDK logs, system logs (ActivityManager, PackageManager), and crash logs (FATAL EXCEPTIONS, ANR, native crashes).

Supports incremental polling (`incrementalMode`) so you only get logs since the last call — useful for continuous monitoring without duplicate entries.

Log filtering uses `adb logcat` with PID-based filtering derived from the package name, ensuring only logs from the target app are returned.

## Parameters

<!-- TOOL_PARAMETERS_START -->
| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| count | number |  | Number of recent log lines to retrieve (default 100) |
| package | string | ✓ | Package name whose logs to retrieve |
| serial | string |  | Optional device serial to target when multiple Android devices are connected |
<!-- TOOL_PARAMETERS_END -->

## Notes

- WebView logs may contain duplicate entries if both `includeWebViewLogs` and `includeAppLogs` are enabled.
- `incrementalMode` tracks the last poll timestamp per package in-memory for the MCP server session lifetime.
- Use `since` for one-shot historical queries; use `incrementalMode` for repeated polling loops.

## Examples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp"
}
```
<!-- TOOL_EXAMPLES_END -->
