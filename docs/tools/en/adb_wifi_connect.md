# adb_wifi_connect

Connect to an Android device via ADB WiFi.

## Description

Establishes an ADB connection to a device over the network. The device must have **Wireless debugging** (Android 11+) or **ADB over WiFi** enabled in Developer Options.

Either `ip` or `host` can be used interchangeably.

## Parameters

<!-- TOOL_PARAMETERS_START -->
| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| host | string | ✓ | IP address or hostname of the device |
| port | number | ✓ | TCP port of the ADB daemon on the device |
| serial | string |  | Optional device serial (unused for connect) |
<!-- TOOL_PARAMETERS_END -->

## Examples

<!-- TOOL_EXAMPLES_START -->
```json
{
  "host": "192.168.1.100",
  "port": 5555
}
```
<!-- TOOL_EXAMPLES_END -->
