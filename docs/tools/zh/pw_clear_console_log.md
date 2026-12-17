# pw_clear_console_log

清除已连接 WebView 的已捕获控制台日志缓冲区。

## 描述

重置从已连接 WebView 累积条目的内存控制台日志缓冲区。清除后，`pw_get_console_log` 将仅返回在此调用之后记录的条目。

## 参数

<!-- TOOL_PARAMETERS_START -->
| 参数 | 类型 | 必填 | 描述 |
|-----------|------|----------|-------------|
| serial | string |  | 可选设备序列号 |
<!-- TOOL_PARAMETERS_END -->

## 示例

```json
{}
```
