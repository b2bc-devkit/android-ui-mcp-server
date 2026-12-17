# adb_forward_port

Manage ADB port forwarding between the host machine and the Android device.

## Description

Forward a local TCP port on the host machine to a port or abstract socket on the device. Also supports reverse forwarding (device → host) and listing or removing existing forwards.

### Actions

| Action | Description |
|--------|-------------|
| `add` | Forward `host tcp:<localPort>` → `device <remote>` |
| `remove` | Remove a forwarding rule for `localPort` |
| `list` | List all active port forwards |

## Parameters

<!-- TOOL_PARAMETERS_START -->
| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| local | string | ✓ | Local endpoint spec, e.g. 'tcp:8080' |
| remote | string | ✓ | Device endpoint spec, e.g. 'tcp:8080' |
| serial | string | ✓ | Device serial to target (required) |
<!-- TOOL_PARAMETERS_END -->

## Examples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "serial": "emulator-5554",
  "local": "tcp:8080",
  "remote": "tcp:8080"
}
```
<!-- TOOL_EXAMPLES_END -->
