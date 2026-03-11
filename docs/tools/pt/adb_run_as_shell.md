<!-- TODO: translate to Português -->
# adb_run_as_shell

Execute a shell command on the device using Android `run-as` (application UID context).

## Description

Runs a shell command as if it were executed by the app itself, in its own UID context. This is useful for reading app-private files, accessing the app's internal storage, or running app-bundled binaries.

> **Note**: `run-as` only works for debuggable apps. Release builds or system apps may reject it.

## Parameters

| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| packageName | string | ✓ | Android package name to run as, e.g. `com.example.myapp` |
| command | string | ✓ | Shell command to execute under run-as context |
| serial | string | | Optional device serial when multiple devices are connected |

## Examples

```json
{
  "packageName": "com.example.myapp",
  "command": "ls /data/user/0/com.example.myapp/files"
}
```

```json
{
  "packageName": "com.example.myapp",
  "command": "cat /data/user/0/com.example.myapp/shared_prefs/settings.xml"
}
```
