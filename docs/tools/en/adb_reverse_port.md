# adb_reverse_port

Manage ADB reverse port forwarding from the device to the host machine.

## Description

Reverse-forward a port on the Android device to a port on the host machine. This lets apps running on the device connect to services running on the development machine (e.g., a local API server).

### Actions

| Action | Description |
|--------|-------------|
| `add` | Forward `device tcp:<remotePort>` → `host tcp:<localPort>` |
| `remove` | Remove a reverse forwarding rule |
| `list` | List all active reverse forwards |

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
  "remote": "tcp:8080",
  "local": "tcp:8080"
}
```
<!-- TOOL_EXAMPLES_END -->
