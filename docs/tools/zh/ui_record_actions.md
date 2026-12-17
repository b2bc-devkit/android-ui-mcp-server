# ui_record_actions

开始或停止录制设备上的 UI 交互事件。

## 描述

启动一个录制会话，从设备的事件流中捕获用户发起的 UI 交互（轻触、滑动、按键、文本输入）。录制的内容随后可通过 `ui_play_actions` 回放。

物理交互通过 `getevent` 捕获，因此录制期间由 ADB 工具发起的事件也会被捕获。

### 操作

| 操作 | 描述 |
|--------|-------------|
| `start` | 开始新的录制会话 |
| `stop` | 结束当前录制会话并返回录制的操作 |
| `status` | 检查当前是否有正在进行的录制 |

## 参数

<!-- TOOL_PARAMETERS_START -->
| 参数 | 类型 | 必填 | 描述 |
|-----------|------|----------|-------------|
| serial | string |  | 可选设备序列号 |
<!-- TOOL_PARAMETERS_END -->

## 示例

<!-- TOOL_EXAMPLES_START -->
```json
{}
```
<!-- TOOL_EXAMPLES_END -->
