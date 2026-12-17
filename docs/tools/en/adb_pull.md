# adb_pull

Pull a file from the connected Android device to the local machine.

## Description

Transfers a file from the device's filesystem to a local path using `adb pull`.

## Parameters

<!-- TOOL_PARAMETERS_START -->
| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| localPath | string | ✓ | Destination path on the local machine |
| remotePath | string | ✓ | Path of the file on the device to pull |
| serial | string |  | Optional device serial to target when multiple Android devices are connected |
<!-- TOOL_PARAMETERS_END -->

## Examples

```json
{
  "remotePath": "/sdcard/DCIM/Camera/photo.jpg",
  "localPath": "/Users/me/Downloads/photo.jpg"
}
```
