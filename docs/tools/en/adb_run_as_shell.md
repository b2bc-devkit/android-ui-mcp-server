# adb_run_as_shell

Execute a shell command on the device using Android `run-as` (application UID context).

## Description

Runs a shell command as if it were executed by the app itself, in its own UID context. This is useful for reading app-private files, accessing the app's internal storage, or running app-bundled binaries.

> **Note**: `run-as` only works for debuggable apps. Release builds or system apps may reject it.

## Parameters

<!-- TOOL_PARAMETERS_START -->
| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| command | string | ✓ | Shell command to execute within the package context |
| package | string | ✓ | Debuggable package name to run as |
| serial | string |  | Optional device serial to target when multiple Android devices are connected |
<!-- TOOL_PARAMETERS_END -->

## Examples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp",
  "command": "ls files"
}
```
<!-- TOOL_EXAMPLES_END -->
