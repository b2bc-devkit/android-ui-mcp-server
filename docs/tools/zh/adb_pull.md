# adb_pull

从已连接的 Android 设备拉取文件到本地机器。

## 描述

使用 `adb pull` 将文件从设备文件系统传输到本地路径。

## 参数

| 参数 | 类型 | 必填 | 描述 |
|-----------|------|----------|-------------|
| remotePath | string | ✓ | 设备上的路径，例如 `/sdcard/DCIM/photo.jpg` |
| localPath | string | ✓ | 文件保存的本地路径 |
| serial | string | | 连接多个设备时的可选设备序列号 |

## 示例

```json
{
  "remotePath": "/sdcard/DCIM/Camera/photo.jpg",
  "localPath": "/Users/me/Downloads/photo.jpg"
}
```
