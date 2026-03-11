<!-- TODO: translate to Português -->
# adb_reversePort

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

| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| action | string | ✓ | `add`, `remove`, or `list` |
| remotePort | number | (add/remove) | Device-side TCP port |
| localPort | number | (add) | Host-side TCP port to forward to |
| serial | string | | Optional device serial |

## Examples

```json
{ "action": "add", "remotePort": 3000, "localPort": 3000 }
```

```json
{ "action": "list" }
```
