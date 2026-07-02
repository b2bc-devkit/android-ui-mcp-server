# adb_uninstall

从已连接的 Android 设备卸载应用。

## 描述

使用 `adb uninstall` 从设备移除指定应用。可选在卸载后保留应用的数据和缓存目录。

## 参数

| 参数 | 类型 | 必填 | 默认值 | 描述 |
|-----------|------|----------|---------|-------------|
| packageName | string | ✓ | — | 要卸载的应用包名，例如 `com.example.app` |
| keepData | boolean | | false | 卸载后保留应用数据和缓存目录 |
| serial | string | | — | 连接多个设备时的可选设备序列号 |

## 示例

```json
{ "packageName": "com.example.app" }
```

```json
{ "packageName": "com.example.app", "keepData": true }
```
