# adb_push

Push a file from the local machine to the connected Android device.

## Description

Transfers a local file to the device's filesystem using `adb push`.

## Parameters

<!-- TOOL_PARAMETERS_START -->
| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| localPath | string | ✓ | Local path of the file to push |
| remotePath | string | ✓ | Destination path on the device |
| serial | string |  | Optional device serial to target when multiple Android devices are connected |
<!-- TOOL_PARAMETERS_END -->

## Examples

```json
{
  "localPath": "/Users/me/data/config.json",
  "remotePath": "/sdcard/Android/data/com.example.app/files/config.json"
}
```
