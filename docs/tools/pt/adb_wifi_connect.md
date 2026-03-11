<!-- TODO: translate to Português -->
# adb_wifi_connect

Connect to an Android device via ADB WiFi.

## Description

Establishes an ADB connection to a device over the network. The device must have **Wireless debugging** (Android 11+) or **ADB over WiFi** enabled in Developer Options.

Either `ip` or `host` can be used interchangeably.

## Parameters

| Parameter | Type | Required | Default | Description |
|-----------|------|----------|---------|-------------|
| ip | string | (or host) | — | IP address of the device, e.g. `192.168.1.100`. Can include port: `192.168.1.100:5555`. Alias for `host`. |
| host | string | (or ip) | — | Hostname or IP address of the device. Alias for `ip`. |
| port | number | | 5555 | ADB port on the device |

## Examples

```json
{ "ip": "192.168.1.100" }
```

```json
{ "host": "192.168.1.100", "port": 5555 }
```
