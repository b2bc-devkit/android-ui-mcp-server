# adb_wifi_disconnect

断开 ADB WiFi 设备连接。

## 描述

断开活动的 ADB WiFi 连接。如果未提供 IP，则断开所有已连接的 WiFi 设备。

## 参数

<!-- TOOL_PARAMETERS_START -->
| 参数 | 类型 | 必填 | 描述 |
|-----------|------|----------|-------------|
| host | string | ✓ | 要断开连接的 IP 地址。省略以断开所有 WiFi 设备。 |
| port | number | ✓ | ADB 端口 |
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
