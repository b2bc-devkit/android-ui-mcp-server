# adb_uninstall

从已连接的 Android 设备卸载应用。

## 描述

使用 `adb uninstall` 从设备移除指定应用。可选在卸载后保留应用的数据和缓存目录。

## 参数

<!-- TOOL_PARAMETERS_START -->
| 参数 | 类型 | 必填 | 描述 |
|-----------|------|----------|-------------|
| keepData | boolean |  | 卸载后保留应用数据和缓存目录 |
| package | string | ✓ | 要卸载的应用包名，例如 `com.example.app` |
| serial | string |  | 连接多个设备时的可选设备序列号 |
<!-- TOOL_PARAMETERS_END -->

## 示例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "package": "com.example.myapp"
}
```
<!-- TOOL_EXAMPLES_END -->
