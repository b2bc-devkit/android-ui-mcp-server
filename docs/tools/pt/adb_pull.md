<!-- TODO: translate to Português -->
# adb_pull

Pull a file from the connected Android device to the local machine.

## Description

Transfers a file from the device's filesystem to a local path using `adb pull`.

## Parameters

| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| remotePath | string | ✓ | Path on the device, e.g. `/sdcard/DCIM/photo.jpg` |
| localPath | string | ✓ | Local path where the file should be saved |
| serial | string | | Optional device serial when multiple devices are connected |

## Examples

```json
{
  "remotePath": "/sdcard/DCIM/Camera/photo.jpg",
  "localPath": "/Users/me/Downloads/photo.jpg"
}
```
