# adb_wifi_connect

通过 ADB WiFi 连接到 Android 设备。

## 描述

通过网络建立与设备的 ADB 连接。设备必须在开发者选项中启用 **无线调试**（Android 11+）或 **ADB over WiFi**。

`ip` 或 `host` 可互换使用。

## 参数

<!-- TOOL_PARAMETERS_START -->
| 参数 | 类型 | 必填 | 描述 |
|-----------|------|----------|-------------|
| host | string | ✓ | 设备的主机名或 IP 地址。`ip` 的别名。 |
| port | number | ✓ | 设备上的 ADB 端口 |
| serial | string |  | 可选设备序列号 |
<!-- TOOL_PARAMETERS_END -->

## 示例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "host": "192.168.1.100",
  "port": 5555
}
```
<!-- TOOL_EXAMPLES_END -->
