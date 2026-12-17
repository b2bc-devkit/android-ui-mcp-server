# diag_logs

读取 MCP 服务器自身的内部诊断日志 —— 与管理界面“诊断”面板中显示的同一数据流。

## 描述

返回服务器内部日志环形缓冲区中的最近行（最多保留 1000 行）。这是服务器自身的运行时输出：无线配对和 mDNS 发现、adb 服务器健康状况和重启、scrcpy 实时预览和 UIAutomator2 生命周期、模拟器跟踪、MCP 客户端连接以及工具调用追踪。

使用此工具诊断服务器本身 —— 配对失败的原因、设备是否被发现、工具调用期间发生了什么。如需**来自 Android 设备**的日志，请改用 `adb_logcat` 或 `adb_app_logs`。

每行都是自描述的，格式为 `[<rfc3339 时间戳>] [<级别>] <消息>`，其中消息文本通常以方括号组件标签开头，如 `[ADB]`、`[DAEMON]`、`[SCRCPY]`、`[UIA2]`、`[EMULATOR]`、`[NET]` 或 `[MCP]`。少数状态行（向导进度、终端回显）没有时间戳/级别前缀，按 `info` 级别处理，组件为 `other`。

## 参数

<!-- TOOL_PARAMETERS_START -->
| 参数 | 类型 | 必填 | 描述 |
|-----------|------|----------|-------------|
| component | string |  | 规范组件标签过滤器（小写，例如 `adb`、`daemon`、`scrcpy`、`uia2`、`emulator`、`net`、`diagnostics`；无标签行使用 `other`） |
| count | number |  | 返回最近匹配的行数（最多 1000） |
| level | string |  | 最低严重级别：`trace`、`debug`、`info`、`warn` 或 `error`。`warn` 返回警告和错误；`error` 仅返回错误 |
| search | string |  | 对原始行进行不区分大小写的子串过滤（例如设备序列号、IP 端点、`track-devices`） |
<!-- TOOL_PARAMETERS_END -->

## 结果字段

| 字段 | 描述 |
|-------|-------------|
| lines | 匹配的日志行，最旧的在前 |
| count | 返回的行数 |
| matched | 按 `count` 截断前匹配过滤器的总行数 |
| bufferLines | 服务器缓冲区当前保留的总行数 |
| components | 缓冲区中当前存在的组件标签的排序列表 —— 用于发现 `component` 过滤器的可用值 |

## 示例

```json
{ "count": 200, "level": "warn" }
```

```json
{ "component": "adb", "level": "error", "count": 50 }
```

```json
{ "search": "emulator-5554", "count": 100 }
```
