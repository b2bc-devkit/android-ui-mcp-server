# pw_wait_for_text_change

等待元素文本满足包含/不包含条件。

## 描述

在 WebView 中以可配置的间隔轮询元素的文本内容，直到满足条件：要么等待文本包含特定字符串（`containsText`），要么等待文本不再包含特定字符串（`notContainsText`）。两个条件可以组合使用。轮询会持续到超时为止。

## 参数

<!-- TOOL_PARAMETERS_START -->
| 参数 | 类型 | 必填 | 默认值 | 描述 |
|-----------|------|----------|---------|-------------|
| originalText | string | ✓ | — | 用于比较的原始文本内容 |
| selector | string | ✓ | — | 要观察文本的目标选择器 |
| serial | string |  | — | 可选设备序列号 |
| timeoutMs | number |  | `5000` | 最大等待时间（毫秒） |
<!-- TOOL_PARAMETERS_END -->

## 注意事项

- 需要活跃的 WebView 连接（先使用 `ui_webview connect` 或任何 `pw_*` 工具）
- 应至少提供 `containsText` 或 `notContainsText` 之一
- 两个条件可以组合使用 — 当两者都满足时轮询停止
- 如果超时未匹配，则返回 `matched: false`（同时 `success: true`）

## 示例

<!-- TOOL_EXAMPLES_START -->
```json
{
  "selector": "#submit-button",
  "originalText": "Loading"
}
```
<!-- TOOL_EXAMPLES_END -->
