# adb_get_permissions

List all permissions declared and requested by a package, including grant status.

## Description

Returns all permissions declared in the app's `AndroidManifest.xml`, whether each is granted or denied, and the permission type (`dangerous`, `normal`, `signature`, or `unknown`).

Useful for debugging permission-related issues without reading logcat noise.

## Parameters

<!-- TOOL_PARAMETERS_START -->
| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| package | string | ✓ | Package name to inspect |
| serial | string |  | Optional device serial to target when multiple Android devices are connected |
<!-- TOOL_PARAMETERS_END -->

## Examples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp"
}
```
<!-- TOOL_EXAMPLES_END -->
