<!-- TODO: translate to Português -->
# adb_forwardPort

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

| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| action | string | ✓ | `add`, `remove`, or `list` |
| localPort | number | (add/remove) | Host-side TCP port |
| remote | string | (add) | Device target, e.g. `tcp:8080` or `localabstract:my_socket` |
| serial | string | | Optional device serial |

## Examples

```json
{ "action": "add", "localPort": 8080, "remote": "tcp:8080" }
```

```json
{ "action": "list" }
```

```json
{ "action": "remove", "localPort": 8080 }
```
