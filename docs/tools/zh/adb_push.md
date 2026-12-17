# adb_push

从本地机器推送文件到已连接的 Android 设备。

## 描述

使用 `adb push` 将本地文件传输到设备文件系统。

## 参数

<!-- TOOL_PARAMETERS_START -->
| 参数 | 类型 | 必填 | 描述 |
|-----------|------|----------|-------------|
| localPath | string | ✓ | 要推送的文件本地路径 |
| remotePath | string | ✓ | 文件保存的设备上的远程路径 |
| serial | string |  | 连接多个设备时的可选设备序列号 |
<!-- TOOL_PARAMETERS_END -->

## 示例

```json
{
  "localPath": "/Users/me/data/config.json",
  "remotePath": "/sdcard/Android/data/com.example.app/files/config.json"
}
```
