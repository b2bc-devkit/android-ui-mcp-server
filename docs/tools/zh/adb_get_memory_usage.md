# adb_get_memory_usage

获取 Android 应用的内存使用统计信息。

## 描述

返回 PSS（比例集大小）明细，包括原生堆、Dalvik 堆、图形、栈和总内存。所有值以千字节为单位。

底层使用 `adb shell dumpsys meminfo <packageName>`。

## 参数

| 参数 | 类型 | 必填 | 描述 |
|-----------|------|----------|-------------|
| packageName | string | ✓ | 应用包名，例如 `com.example.myapp` |
| serial | string | | 连接多个设备时的可选设备序列号 |

## 示例

```json
{ "packageName": "com.example.myapp" }
```
