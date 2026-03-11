<!-- TODO: translate to Português -->
# adb_push

Push a file from the local machine to the connected Android device.

## Description

Transfers a local file to the device's filesystem using `adb push`.

## Parameters

| Parameter | Type | Required | Description |
|-----------|------|----------|-------------|
| localPath | string | ✓ | Local path of the file to push |
| remotePath | string | ✓ | Remote path on the device where the file should be saved |
| serial | string | | Optional device serial when multiple devices are connected |

## Examples

```json
{
  "localPath": "/Users/me/data/config.json",
  "remotePath": "/sdcard/Android/data/com.example.app/files/config.json"
}
```
