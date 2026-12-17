# adb_logcat

查看已连接 Android 设备的原始日志。

## 描述

检索最近的 logcat 输出，可选按日志级别、包名或 logcat 过滤规范进行过滤。当提供 `packageName` 且 `strict` 为 `true` 时，仅返回该应用 PID 的日志。

## 参数

<!-- TOOL_PARAMETERS_START -->
| 参数 | 类型 | 必填 | 描述 |
|-----------|------|----------|-------------|
| count | number |  | 要检索的最近日志行数 |
| filter | string |  | Logcat 过滤规范，例如 `*:E` 仅显示错误，`MyTag:D *:S` 仅显示特定标签 |
| serial | string |  | 可选设备序列号 |
<!-- TOOL_PARAMETERS_END -->

## 过滤示例

| 过滤器 | 含义 |
|--------|---------|
| `*:E` | 任意标签中仅错误级别及以上 |
| `MyTag:D *:S` | `MyTag` 的 Debug，静默其他所有 |
| `ActivityManager:I *:S` | 仅 ActivityManager 的 Info |

## 示例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "count": 100,
  "filter": "*:E"
}
```
<!-- TOOL_EXAMPLES_END -->
