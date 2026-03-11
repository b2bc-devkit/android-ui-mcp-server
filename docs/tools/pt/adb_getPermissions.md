<!-- TODO: translate to Português -->
# adb_getPermissions

List all permissions declared and requested by a package, including grant status.

## Description

Returns all permissions declared in the app's `AndroidManifest.xml`, whether each is granted or denied, and the permission type (`dangerous`, `normal`, `signature`, or `unknown`).

Useful for debugging permission-related issues without reading logcat noise.

## Parameters

| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| packageName | string | ✓ | Package name, e.g. `com.example.app` |
| serial | string | | Device serial number (optional, uses first device if omitted) |

## Examples

```json
{ "packageName": "com.example.app" }
```
