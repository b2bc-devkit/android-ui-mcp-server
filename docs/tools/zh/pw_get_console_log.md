# pw_get_console_log

检索从已连接 WebView 捕获的控制台日志条目。

## 描述

返回自上次连接或清除缓冲区以来从已连接 WebView 捕获的控制台日志条目。条目包括日志级别、消息、时间戳，以及可用时的源位置。

## 参数

| 参数 | 类型 | 必填 | 默认值 | 描述 |
|-----------|------|----------|---------|-------------|
| limit | number | | 100 | 要返回的最大条目数（最近的） |
| level | string | | — | 按日志级别过滤（`log`、`info`、`warn`、`error`、`debug`）。省略时返回所有级别 |
| packageName | string | | — | 可选包名（保留供将来使用） |

## 注意事项

- 日志捕获在建立 WebView 连接时开始
- 使用 `pw_clear_console_log` 重置缓冲区
- 断开连接时缓冲区会自动清除

## 示例

```json
{ "limit": 50 }
```

```json
{ "level": "error", "limit": 20 }
```
