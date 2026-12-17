# pw_get_console_log

检索从已连接 WebView 捕获的控制台日志条目。

## 描述

返回自上次连接或清除缓冲区以来从已连接 WebView 捕获的控制台日志条目。条目包括日志级别、消息、时间戳，以及可用时的源位置。

## 参数

<!-- TOOL_PARAMETERS_START -->
| 参数 | 类型 | 必填 | 描述 |
|-----------|------|----------|-------------|
| serial | string |  | 可选设备序列号 |
<!-- TOOL_PARAMETERS_END -->

## 注意事项

- 日志捕获在建立 WebView 连接时开始
- 使用 `pw_clear_console_log` 重置缓冲区
- 断开连接时缓冲区会自动清除

## 示例

<!-- TOOL_EXAMPLES_START -->
```json
{}
```
<!-- TOOL_EXAMPLES_END -->
