<!-- TODO: translate to Português -->
# adb_wifi_disconnect

Disconnect from an ADB WiFi device.

## Description

Disconnects an active ADB WiFi connection. If no IP is provided, disconnects from all connected WiFi devices.

## Parameters

| Parameter | Type | Required | Default | Description |
|-----------|------|----------|---------|-------------|
| ip | string | | — | IP address to disconnect from. Omit to disconnect from all WiFi devices. |
| port | number | | 5555 | ADB port |

## Examples

Disconnect from a specific device:
```json
{ "ip": "192.168.1.100" }
```

Disconnect from all WiFi devices:
```json
{}
```
