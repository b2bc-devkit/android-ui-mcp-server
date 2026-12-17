# adb_wifi_disconnect

Disconnect from an ADB WiFi device.

## Description

Disconnects an active ADB WiFi connection. If no IP is provided, disconnects from all connected WiFi devices.

## Parameters

<!-- TOOL_PARAMETERS_START -->
| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| host | string | ✓ | IP address or hostname of the device |
| port | number | ✓ | TCP port of the ADB daemon on the device |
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
