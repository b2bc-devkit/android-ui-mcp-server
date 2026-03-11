<!-- TODO: translate to Português -->
# adb_shell

Execute a shell command on the connected Android device.

## Description

Runs an arbitrary shell command via `adb shell` and returns its output. Can be used for querying device state, managing packages, inspecting filesystem, and more.

## Parameters

| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| command | string | ✓ | The shell command to execute |
| serial | string | | Optional device serial when multiple devices are connected |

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
