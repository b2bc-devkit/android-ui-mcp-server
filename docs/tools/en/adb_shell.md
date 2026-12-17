# adb_shell

Execute a shell command on the connected Android device.

## Description

Runs an arbitrary shell command via `adb shell` and returns its output. Can be used for querying device state, managing packages, inspecting filesystem, and more.

## Parameters

<!-- TOOL_PARAMETERS_START -->
| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| command | string | ✓ | The shell command to execute |
| runAs | string |  | Optional package name to execute command via `run-as <package>` context |
| serial | string |  | Optional device serial to target when multiple Android devices are connected |
| timeoutMs | number |  | Optional timeout hint in milliseconds |
<!-- TOOL_PARAMETERS_END -->

## Common Commands

| Command | Description |
|---------|-------------|
| `pm list packages` | List all installed packages |
| `pm list packages -3` | List third-party packages only |
| `dumpsys battery` | Battery state |
| `getprop ro.build.version.release` | Android version |
| `settings get global airplane_mode_on` | Get a global setting |
| `input keyevent 26` | Press power button |

## Examples

```json
{ "command": "pm list packages -3" }
```

```json
{ "command": "getprop ro.product.model" }
```
