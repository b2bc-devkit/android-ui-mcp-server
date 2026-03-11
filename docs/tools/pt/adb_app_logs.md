# adb_app_logs

Obter logs abrangentes e categorizados de um aplicativo Android.

## Description

Retrieves logs from multiple sources and organizes them into categories: Java/Kotlin application logs, WebView/React Native/Capacitor JavaScript console logs, native C/C++ NDK logs, system logs (ActivityManager, PackageManager), and crash logs (FATAL EXCEPTIONS, ANR, native crashes).

Supports incremental polling (`incrementalMode`) so you only get logs since the last call — useful for continuous monitoring without duplicate entries.

Log filtering uses `adb logcat` with PID-based filtering derived from the package name, ensuring only logs from the target app are returned.

## Parameters

| Parameter | Type | Required | Default | Description |
|-----------|------|----------|---------|-------------|
| packageName | string | ✓ | — | Package name of the application, e.g. `com.example.myapp` |
| lines | number | | 200 | Max log lines per category |
| logLevel | string | | `DEBUG` | Minimum level: `VERBOSE`, `DEBUG`, `INFO`, `WARN`, `ERROR`, `FATAL` |
| includeAppLogs | boolean | | true | Include Java/Kotlin application logs |
| includeWebViewLogs | boolean | | true | Include WebView/React Native JS console logs |
| includeNativeLogs | boolean | | true | Include native C/C++ NDK logs |
| includeSystemLogs | boolean | | true | Include system logs related to the app |
| includeCrashLogs | boolean | | true | Include crash logs and stack traces |
| since | string | | — | Only return logs since this timestamp (e.g. `"MM-DD HH:MM:SS.mmm"`, or relative like `"1h"`, `"30m"`, `"5s"`) |
| incrementalMode | boolean | | false | Only return logs since the last call to this tool for this package |
| clearBuffer | boolean | | false | Clear logcat buffer before reading |
| serial | string | | — | Target device serial when multiple devices are connected |

## Notes

- WebView logs may contain duplicate entries if both `includeWebViewLogs` and `includeAppLogs` are enabled.
- `incrementalMode` tracks the last poll timestamp per package in-memory for the MCP server session lifetime.
- Use `since` for one-shot historical queries; use `incrementalMode` for repeated polling loops.

## Examples

```json
{ "packageName": "com.example.myapp" }
```

```json
{
  "packageName": "com.example.myapp",
  "logLevel": "ERROR",
  "incrementalMode": true,
  "includeWebViewLogs": true
}
```
